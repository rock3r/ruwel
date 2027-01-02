//! Link, ExternalLink and DropdownLink (Jewel's `Link.kt`, styled by `theme.link`): link-coloured
//! text, underlined while hovered. `external_link` adds the external link icon after the text, as
//! Jewel's `ExternalLink` does, and `dropdown_link` the dropdown chevron, and opens a menu.
//!
//! Both follow Jewel's `LinkImpl`: a row that is clickable with the button role, so the pointer
//! activates a link on release, and Space or Enter activates it once when the key comes up, with
//! the shared code in `activation.rs`. Focus draws the focus halo around the row.
use super::UiKey;
use super::activation::on_activation_keys_tx;
use super::menu::{MenuEntry, MenuProps, MenuStateMut, MenuStateRef, menu_opener};
use super::icons::IconHints;
use super::theme::{LinkStyle, UnderlineBehavior};
use super::{ComponentState, HasIx, Icons, Label, Theme, interactive};
use rune::{El, el, row, text};

/// A Jewel `Link` keyed `key`, drawn at the display's `scale`. Activation calls `on_click`.
#[track_caller]
pub fn link<S: HasIx>(s: &S, t: &Theme, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>, enabled: bool,
                      on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    link_with_style(s, t, &t.link, scale, key, label, enabled, move |s: &mut S, _: &mut rune::Tx| on_click(s))
}

/// [`link`] with a style of its own, as a Jewel `Link` given `style`: the Got It tooltip's links
/// take the theme's style with its own colours. The theme gives the font and the focus outline.
/// `on_click` gets the transaction, and may capture what it needs.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn link_with_style<S: HasIx>(s: &S, t: &Theme, style: &LinkStyle, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                 enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static) -> El {
    link_impl(s, t, style, scale, key, label.into(), None, enabled, on_click)
}

/// A Jewel `ExternalLink` keyed `key`: a link with the theme's external link icon after its text.
/// Activation calls `on_click`, which opens the target.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn external_link<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                               enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    external_link_with_style(s, t, &t.link, icons, scale, key, label, enabled, move |s: &mut S, _: &mut rune::Tx| on_click(s))
}

/// [`external_link`] with a style of its own, as a Jewel `ExternalLink` given `style`.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn external_link_with_style<S: HasIx>(s: &S, t: &Theme, style: &LinkStyle, icons: &Icons, scale: f32, key: impl Into<UiKey>,
                                          label: impl Into<Label>, enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static) -> El {
    let key: UiKey = key.into();
    let icon = link_icon(t, style, icons, scale, style.icons.external_link.new_ui_path, s.ix().state(&key, enabled).enabled);
    link_impl(s, t, style, scale, key, label.into(), Some(icon), enabled, on_click)
}

/// A Jewel `DropdownLink` keyed `key`: a link with the theme's dropdown chevron after its text,
/// whose click, Space or Enter opens the menu `entries` builds (`on_open`), as Jewel's toggles its
/// `expanded`. While the menu is open, its keys go to the menu, and a click on the link is a click
/// outside the menu, which reaches the link, doesn't open the menu again, and then closes it, as
/// Jewel's native popup does (`popup::popup_layer`). The menu itself goes at the window root with
/// `menu::popup_menu` while `open(s)` holds. Jewel then skips the next click (JEWEL-1482,
/// docs/JEWEL_FINDINGS.md); Ruwel's link opens the menu on it.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn dropdown_link<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                               enabled: bool, open: impl Fn(&S) -> bool + 'static, on_open: impl Fn(&mut S) + Clone + 'static, menu: &MenuProps<S, A, M>,
                               entries: Vec<MenuEntry<S>>) -> El {
    let key: UiKey = key.into();
    let icon = link_icon(t, &t.link, icons, scale, t.link.icons.dropdown_chevron.new_ui_path, s.ix().state(&key, enabled).enabled);
    let open = std::rc::Rc::new(open);
    let is_open = open.clone();
    let mut r = link_impl(s, t, &t.link, scale, key.clone(), label.into(), Some(icon), enabled, move |s: &mut S, _: &mut rune::Tx| if !is_open(s) { on_open(s) });
    if !enabled { return r }
    // While the menu has the focus, the link keeps the halo it had when the menu opened, as Compose
    // keeps the link focused behind its popup, with the focus look it got. Rune draws the ring only for the element it
    // focuses, so the link draws it here.
    let ix = s.ix();
    if open(s) && ix.focused.as_ref() != Some(&key) && ix.state(&key, true).focused && (menu.state)(s).opener_ring() {
        r = r.outline(t.global_metrics.outline_width, 0.0, t.global_colors.outlines.focused);
    }
    menu_opener(r, key, move |s: &S| open(s), menu, entries)
}

/// The icon after a link's text: the file at `path`, at the link's icon size.
fn link_icon(t: &Theme, style: &LinkStyle, icons: &Icons, scale: f32, path: &str, enabled: bool) -> Icon {
    let size = &style.metrics.icon_size;
    let hints = IconHints::int_ui(t.is_dark);
    // A disabled link greys its icon with `disabledAppearance`, as Jewel's `LinkImpl` does. The
    // icon has no state variants, so Jewel's `Stateful` hint leaves its file as it is.
    let icon = if enabled { icons.icon_themed(path, &hints, size.width, scale) } else {
        let d = &t.disabled_appearance_values;
        icons.icon_disabled(path, &hints, size.width, scale, [d.brightness, d.contrast, d.alpha])
    };
    // An image inside the link, as Jewel's `Icon` is: the parity run judges its pixels as an image.
    Icon { el: icon.size(size.width, size.height).role("image"), width: size.width, height: size.height }
}

/// The icon after a link's text, and its size in points.
struct Icon { el: El, width: f32, height: f32 }

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn link_impl<S: HasIx>(s: &S, t: &Theme, style: &LinkStyle, scale: f32, key: impl Into<UiKey>, label: Label, icon: Option<Icon>,
                       enabled: bool, on_click: impl Fn(&mut S, &mut rune::Tx) + Clone + 'static) -> El {
    let key: UiKey = key.into();
    let f = s.ix().state(&key, enabled);
    // Jewel's link is focused only if the keyboard gave it the focus. The inspector's state counts as it is.
    let f = ComponentState { focused: f.focused && (super::interaction::is_shown(&key) || s.ix().focus_is_by_keyboard(&key)), ..f };
    let (c, m) = (&style.colors, &style.metrics);
    let color = c.content_for(f, s.ix().is_visited(&key));
    let font = t.body();
    let underline = match style.underline_behavior { UnderlineBehavior::ShowAlways => true, UnderlineBehavior::ShowOnHover => f.hovered };
    // The parent places the row, as in Compose. A Rune column stretches its children, so put a link
    // in a row there, or the focus halo spans the column.
    // The focus halo: Jewel's focus outline, as wide as the theme's and just outside the row, with
    // focusHaloCornerSize corners. Jewel's link counts as focused only when the keyboard moved focus
    // (`InputMode.Keyboard`), so a click focuses it without a halo: Rune's focus ring is the same,
    // drawn only for keyboard focus.
    let mut r = row().key(key.as_str()).role("button").label(label.clone()).focusable(enabled).disabled(!enabled)
        .radius(m.focus_halo_corner_size).center_y().gap(m.text_icon_gap).child(text(label).font(font).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(color));
    // The underline runs under the text only: it is pinned in the row, short of the icon by the
    // icon and the gap, and as far down as the text sits once the row centres it beside the icon.
    // Rune rounds that centring to device pixels, as Compose does (rune-pixel-centring.patch), and
    // the underline is out of the flow, so it takes the same rounding here.
    if underline && f.enabled {
        let (icon_w, icon_h) = icon.as_ref().map_or((0.0, 0.0), |i| (i.width + m.text_icon_gap, i.height));
        // The label is one trimmed line (`El::text_box_trim`), as tall as Compose's: 15.5 pt at 2x.
        let line = t.default_text_style.compose_lines(scale).map_or(font.line_height, |c| c.single / scale);
        let text_top = centred_on_pixels((line.max(icon_h) - line) / 2.0, scale);
        let (top, thickness) = underline_box(font.size, line);
        r = r.child(el().pin(Some(0.0), Some(text_top + top), Some(icon_w), None).h(thickness).fill(color));
    }
    if let Some(icon) = icon { r = r.child(icon.el); }
    let r = super::interaction::focus_ring(r, &key, f, t.global_metrics.outline_width, t.global_colors.outlines.focused);
    let r = interactive::<S>(r, key.clone(), enabled);
    if !enabled { return r; }
    let (visited_key, token, run) = (key.clone(), s.ix().visit_token(&key), super::app_view::Run::current());
    let on_click = move |s: &mut S, tx: &mut rune::Tx| {
        let _ = &token;
        s.ix_mut().visit(&visited_key, run.as_ref());
        on_click(s, tx)
    };
    let press = on_click.clone();
    let r = r.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s, tx) });
    on_activation_keys_tx::<S>(r, key, on_click)
}

/// `offset` rounded to whole device pixels at `scale`, half up, as Rune places a centred child.
fn centred_on_pixels(offset: f32, scale: f32) -> f32 {
    if scale > 0.0 { (offset * scale + 0.5).floor() / scale } else { offset }
}

/// Inter's underline, from its `post` and `hhea` tables (units per em 2048): the underline is
/// centred 348 units below the baseline and is 140 units thick; the ascent is 1984 units and the
/// descent 494.
const INTER_UNITS_PER_EM: f32 = 2048.0;
const INTER_UNDERLINE_POSITION: f32 = 348.0;
const INTER_UNDERLINE_THICKNESS: f32 = 140.0;
const INTER_ASCENT: f32 = 1984.0;
const INTER_DESCENT: f32 = 494.0;

/// The top and the thickness of a link's underline, in points from the top of a label of Inter at
/// `size` in a line `line_height` tall. Skia draws Compose's underline from the font's metrics,
/// centred on the font's underline position below the baseline, at fractional positions; Rune's
/// span underline is a whole pixel thick, a fixed 2 points under the baseline. The baseline sits
/// where the line box centres the font's ascent and descent.
fn underline_box(size: f32, line_height: f32) -> (f32, f32) {
    let em = size / INTER_UNITS_PER_EM;
    let (ascent, descent) = (INTER_ASCENT * em, INTER_DESCENT * em);
    let baseline = (line_height - (ascent + descent)) / 2.0 + ascent;
    let thickness = INTER_UNDERLINE_THICKNESS * em;
    (baseline + INTER_UNDERLINE_POSITION * em - thickness / 2.0, thickness)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Color, Cx, Env, Key, KeyEvent, Mods, Runtime, col};
    use std::sync::Arc;

    /// An external link and a link, each counting its activations; `enabled` turns both off.
    struct S { ix: Ix, icons: Icons, opened: u32, clicked: u32, enabled: bool, gone: bool }
    impl Default for S {
        fn default() -> Self { S { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), opened: 0, clicked: 0, enabled: true, gone: false } }
    }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, cx: &mut Cx<S>) -> El {
        let t = Theme::light();
        col().child(row().child(external_link(s, &t, &s.icons, cx.env().scale, "xl", "Docs", s.enabled, |s| s.opened += 1)))
            .child(row().child(link(s, &t, cx.env().scale, "lnk", "Website", s.enabled, |s| s.clicked += 1)))
    }
    fn runtime() -> Runtime<S> {
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 80.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt
    }
    fn key(name: &str) -> KeyEvent {
        let key = match name { "Tab" => Key::Tab, "Enter" => Key::Enter, _ => Key::Text(" ".into()) };
        KeyEvent { key, mods: Mods::default() }
    }
    fn step(rt: &mut Runtime<S>, f: impl FnOnce(&mut Runtime<S>)) { f(rt); rt.frame(1.0 / 60.0); }

    /// As Jewel's `clickable` link: Space or Enter going down shows the press, repeats do
    /// nothing, the release activates once, and a press whose focus moves on ends without one.
    #[test]
    fn space_and_enter_press_on_the_way_down_and_activate_once_on_release() {
        let mut rt = runtime();
        step(&mut rt, |rt| rt.key(key("Tab")));
        for name in ["Space", "Enter"] {
            let before = rt.state.opened;
            step(&mut rt, |rt| rt.key(key(name)));
            assert_eq!((rt.state.opened, rt.state.ix.pressed.as_deref()), (before, Some("xl")), "{name} down presses and does not activate");
            for _ in 0..3 { step(&mut rt, |rt| rt.repeat_key(key(name))); }
            assert_eq!(rt.state.opened, before, "{name} repeats do nothing");
            step(&mut rt, |rt| { rt.key_up(key(name)); });
            assert_eq!((rt.state.opened, rt.state.ix.pressed.as_deref()), (before + 1, None), "{name} release activates once");
        }
        let (opened, clicked) = (rt.state.opened, rt.state.clicked);
        step(&mut rt, |rt| rt.key(key("Space")));
        step(&mut rt, |rt| rt.key(key("Tab")));
        rt.frame(1.0 / 60.0);
        assert_eq!((rt.state.ix.focused.as_deref(), rt.state.ix.pressed.as_deref()), (Some("lnk"), None), "moving focus on ends the press");
        step(&mut rt, |rt| { rt.key_up(key("Space")); });
        assert_eq!((rt.state.opened, rt.state.clicked), (opened, clicked), "the release activates neither link");
    }

    /// A link disabled while Space is held does not activate when Space comes up, and does not
    /// show a press when it is enabled again, as Compose cancels the press of a disabled clickable.
    #[test]
    fn a_link_disabled_during_a_held_press_does_not_activate() {
        let mut rt = runtime();
        step(&mut rt, |rt| rt.key(key("Tab")));
        step(&mut rt, |rt| rt.key(key("Space")));
        assert_eq!(rt.state.ix.pressed.as_deref(), Some("xl"));
        step(&mut rt, |rt| rt.update(|s, _| s.enabled = false));
        step(&mut rt, |rt| { rt.key_up(key("Space")); });
        step(&mut rt, |rt| rt.update(|s, _| s.enabled = true));
        assert_eq!((rt.state.opened, rt.state.ix.state("xl", true).pressed), (0, false));
    }

    /// Jewel shows the focus halo only when the keyboard moved focus: a click focuses the link
    /// without it, and Tab shows it.
    #[test]
    fn a_click_focuses_without_the_halo_and_tab_shows_it() {
        let mut rt = runtime();
        let (x, y) = rt.find("lnk").unwrap();
        step(&mut rt, |rt| { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); });
        let lnk = |rt: &Runtime<S>| rt.elements().into_iter().find(|e| e.key.as_deref() == Some("lnk")).unwrap();
        assert_eq!((rt.state.clicked, lnk(&rt).focused, lnk(&rt).focus_visible), (1, true, false));
        step(&mut rt, |rt| rt.key(key("Tab")));
        step(&mut rt, |rt| rt.key(key("Tab")));
        assert_eq!((lnk(&rt).focused, lnk(&rt).focus_visible), (true, true));
    }

    /// The external link is its text, then the 16 pt external link icon, with Jewel's 0 pt gap.
    #[test]
    fn an_external_link_draws_its_icon_after_its_text() {
        let rt = runtime();
        let els = rt.elements();
        let xl = els.iter().find(|e| e.key.as_deref() == Some("xl")).unwrap();
        let icon = els.iter().rfind(|e| e.path.starts_with(&format!("{}/", xl.path)) && e.text.is_none()).unwrap();
        assert_eq!(([icon.rect[2], icon.rect[3]], icon.rect[0] + icon.rect[2]), ([16.0, 16.0], xl.rect[0] + xl.rect[2]));
    }

    /// Hovered at 2x, the external link's 15.5 pt text sits 0.25 pt down beside its 16 pt icon, which
    /// Rune rounds to 0.5 pt: its underline goes down with it, and stays the same distance under it.
    #[test]
    fn the_underline_follows_the_text_where_centring_rounds_it() {
        let mut rt = runtime();
        let (x, y) = rt.find("xl").unwrap();
        step(&mut rt, |rt| rt.pointer_move(x, y));
        let els = rt.elements();
        let xl = els.iter().find(|e| e.key.as_deref() == Some("xl")).unwrap();
        let inside: Vec<_> = els.iter().filter(|e| e.path.starts_with(&format!("{}/", xl.path))).collect();
        let text = inside.iter().find(|e| e.text.is_some()).unwrap();
        let line = inside.iter().find(|e| e.text.is_none() && e.rect[3] < 1.0).unwrap();
        let (top, _) = underline_box(13.0, 15.5);
        assert_eq!(text.rect[1] - xl.rect[1], 0.5, "the text is centred on device pixels");
        // Rune keeps layout lengths to a 128th of a point, well under the 0.25 pt this is about.
        assert!((line.rect[1] - text.rect[1] - top).abs() < 0.01, "{} under the text, want {top}", line.rect[1] - text.rect[1]);
    }

    /// Inter at 13 pt in Ruwel's 15.5 pt line: the baseline is 12.48 pt down, and Skia's underline
    /// is 0.89 pt thick, centred 2.21 pt under it.
    #[test]
    fn the_underline_follows_inters_metrics() {
        let (top, thickness) = underline_box(13.0, 15.5);
        assert!((thickness - 0.8887).abs() < 1e-3, "{thickness}");
        assert!((top - 14.2437).abs() < 1e-3, "{top}");
    }

    /// A link and an external link given a style of their own take its colour, as the Got It
    /// tooltip's links take the tooltip's link colour.
    #[test]
    fn links_given_a_style_take_its_colour() {
        let red = rune::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
        fn styled(t: &Theme, red: rune::Color) -> LinkStyle {
            let mut st = t.link.clone();
            let c = &mut st.colors;
            (c.content, c.content_focused, c.content_pressed, c.content_hovered, c.content_visited) = (red, red, red, red, red);
            st
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let t = Theme::light();
            let red = rune::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
            let st = styled(&t, red);
            col().child(row().child(external_link_with_style(s, &t, &st, &s.icons, cx.env().scale, "xl", "Docs", true, |_: &mut S, _: &mut rune::Tx| {})))
                .child(row().child(link_with_style(s, &t, &st, cx.env().scale, "lnk", "Website", true, |_: &mut S, _: &mut rune::Tx| {})))
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 80.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        for label in ["Docs", "Website"] {
            let e = els.iter().find(|e| e.text.as_deref() == Some(label)).unwrap();
            assert_eq!(e.text_color, Some(red), "{label}");
        }
    }

    const HOVERED: Color = Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 };
    const FOCUSED: Color = Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 };
    const VISITED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };

    /// The links of [`view`], with a colour of its own for each state.
    fn coloured() -> Runtime<S> {
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let mut t = Theme::light();
            let c = &mut t.link.colors;
            (c.content_hovered, c.content_focused, c.content_visited) = (HOVERED, FOCUSED, VISITED);
            let scale = cx.env().scale;
            col().child(row().child(external_link(s, &t, &s.icons, scale, "xl", "Docs", true, |s| s.opened += 1)))
                .children((!s.gone).then(|| row().child(link(s, &t, scale, "lnk", "Website", s.enabled, |s| s.clicked += 1))))
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (240.0, 80.0), Env::new(false, 2.0));
        rt.frame(0.0);
        rt
    }
    fn colour(rt: &Runtime<S>, label: &str) -> Color { rt.elements().into_iter().find(|e| e.text.as_deref() == Some(label)).unwrap().text_color.unwrap() }
    fn click(rt: &mut Runtime<S>, key: &str) {
        let (x, y) = rt.find(key).unwrap();
        step(rt, |rt| rt.pointer_move(x, y));
        step(rt, |rt| rt.pointer_down(x, y));
        step(rt, |rt| rt.pointer_up(x, y));
    }

    /// A link that was activated has its visited colour, with a click or a key, while the pointer isn't on it and the keyboard hasn't
    /// moved the focus to it, as in Jewel.
    #[test]
    fn an_activated_link_has_its_visited_colour() {
        let mut rt = coloured();
        let normal = colour(&rt, "Website");
        click(&mut rt, "lnk");
        assert_eq!(colour(&rt, "Website"), HOVERED, "the pointer is on it");
        step(&mut rt, |rt| rt.pointer_move(230.0, 70.0));
        assert_eq!((colour(&rt, "Website"), colour(&rt, "Docs")), (VISITED, normal), "a click's focus has no look");
        step(&mut rt, |rt| rt.key(key("Tab")));
        step(&mut rt, |rt| rt.key(key("Enter")));
        step(&mut rt, |rt| { rt.key_up(key("Enter")); });
        assert_eq!((rt.state.opened, colour(&rt, "Docs")), (1, FOCUSED));
        step(&mut rt, |rt| rt.key(key("Tab")));
        assert_eq!((colour(&rt, "Docs"), colour(&rt, "Website")), (VISITED, FOCUSED));
    }

    /// Jewel remembers the visit in the composition, for one value of `enabled`.
    #[test]
    fn a_link_that_goes_or_is_disabled_forgets_the_visit() {
        for (what, change) in [("gone", (|s: &mut S, on| s.gone = !on) as fn(&mut S, bool)), ("disabled", |s, on| s.enabled = on)] {
            let mut rt = coloured();
            let normal = colour(&rt, "Website");
            click(&mut rt, "lnk");
            step(&mut rt, |rt| rt.pointer_move(230.0, 70.0));
            for _ in 0..3 { step(&mut rt, |rt| rt.update(|_, _| {})); }
            assert_eq!(colour(&rt, "Website"), VISITED, "{what}: it stays while the link does");
            for on in [false, true] { step(&mut rt, |rt| rt.update(|s, tx| { tx.instant(); change(s, on) })); step(&mut rt, |_| {}); }
            assert_eq!(colour(&rt, "Website"), normal, "{what}");
        }
    }

    struct Rows { ix: Ix, icons: Icons, clicks: [u32; 2], opened: [u32; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// Links built from rows, each callback capturing its row's index (#442): a click acts on its
    /// own row only.
    #[test]
    fn callbacks_capture_their_row() {
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0);
            for (row_ix, (l, xl)) in [("lnk_0", "xl_0"), ("lnk_1", "xl_1")].into_iter().enumerate() {
                c = c.child(row().gap(8.0)
                    .child(link(s, &t, cx.env().scale, l, "Website", true, move |s: &mut Rows| s.clicks[row_ix] += 1))
                    .child(external_link(s, &t, &s.icons, cx.env().scale, xl, "Docs", true, move |s: &mut Rows| s.opened[row_ix] += 1)));
            }
            c
        }
        let s = Rows { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: [0; 2], opened: [0; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (240.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        for (k, t0) in [("lnk_1", 0.1), ("xl_0", 0.3)] {
            let (x, y) = rt.find(k).unwrap();
            rt.pointer_move(x, y);
            rt.pointer_down(x, y);
            rt.frame(t0);
            rt.pointer_up(x, y);
            rt.frame(t0 + 0.1);
        }
        assert_eq!((rt.state.clicks, rt.state.opened), ([0, 1], [1, 0]));
    }
}
