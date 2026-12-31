//! Tab strips (Jewel's `TabStrip.kt` and `Tabs.kt`, styled by `theme.tab` and
//! `theme.scrollbar.tab_strip`): a row of tabs that scrolls sideways, with a thin scrollbar over
//! its top, one tab selected.
//!
//! As Jewel's `TabStrip` and `TabImpl`:
//!
//! - Each tab is `tab_height` tall with `tab_padding` at its sides. It fills with the style's
//!   background for its state, draws its label in the content colour, and draws a rounded underline
//!   `underline_thickness` thick along its bottom in the underline colour (the selected tab's only,
//!   in every Int UI style).
//! - A tab with an icon draws it before its label, `tab_content_spacing` apart and centred
//!   across, as Jewel's `SimpleTabContent` does. The icon is drawn at its own size, 16 points for
//!   the IntelliJ Platform icons.
//! - The content's opacity (the icon's and the label's) follows `theme.tab.editor.content_alpha` in
//!   every style, as Jewel's `tabContentAlpha` reads `JewelTheme.editorTabStyle`.
//! - A closable tab ends with the close icon, `close_content_gap` after its content. A default tab
//!   always shows it; an editor tab only while hovered or selected, and keeps its room otherwise. The
//!   icon takes its hovered and pressed variants under the pointer, and a click on it closes the tab.
//! - A click on a tab selects it. The strip takes focus from Tab, without an outline. While it has
//!   focus, Left and Right select the tab before and after (wrapping around) when the key goes down,
//!   and Home and End the first and last when it comes up.
//! - When the selected tab changes or moves along the strip, however that happens, the strip
//!   scrolls just far enough to show it, as Jewel's `LaunchedEffect` on its coordinates does. Jewel
//!   animates that scroll; Ruwel jumps.
//! - A click with the middle mouse button on a tab asks to close it, closable or not, and leaves the
//!   selection where it was, as Jewel's `onPointerEvent(Release)` on the tab does.
use super::checkbox::{pick, stateful_suffix};
use super::icons::{IconHints, IconKey};
use super::scrollable_container::{HasScrolls, ScrollKeys, horizontal_scroll_with_top_bar};
use super::theme::{ScrollbarStyle, TabStyle};
use super::{HasIx, Icons, Label, Theme, UiKey};
use rune::{Cx, El, Key, col, el, row, text};
use std::marker::PhantomData;

/// Which of Jewel's `TabData` kinds a strip's tabs are: they differ only in when the close icon shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind { Default, Editor }

/// One tab: its key, the key of its close icon, its label, its icon if it has one, and whether it
/// can be closed. Its keys and label may be built at run time, such as an open document's (#585);
/// a `const` writes the keys with [`UiKey::lit`] and the label with [`Label::Borrowed`].
#[derive(Clone, Debug)]
pub struct TabItem {
    pub key: UiKey, pub close_key: UiKey, pub label: Label, pub icon: Option<IconKey>, pub closable: bool,
}

/// The keys of a tab strip's parts: the strip (which takes focus), the area that scrolls, its
/// content row, and its scrollbar's track. Only `strip` shows in the accessibility tree, besides the
/// tabs.
#[derive(Clone, Debug)]
pub struct TabStripKeys { pub strip: UiKey, pub area: UiKey, pub content: UiKey, pub scrollbar: UiKey }

/// What a tab strip calls with a tab's index: a `fn`, or a closure that captures what it needs, such
/// as the row of a table the strip is in (#442). It is `Copy`, as a `fn` is.
pub trait TabAction<S>: Fn(&mut S, usize) + Copy + 'static {}
impl<S, F: Fn(&mut S, usize) + Copy + 'static> TabAction<S> for F {}

/// What the strip calls when a tab is selected or closed, with the tab's index. Build it with
/// [`TabActions::new`], in a `const` with `fn`s or in the view with closures that capture what they
/// need.
pub struct TabActions<S, F = fn(&mut S, usize), C = fn(&mut S, usize)> {
    pub on_select: F,
    pub on_close: C,
    /// The app's state type, which only the callbacks name.
    _s: PhantomData<fn(&mut S)>,
}
// By hand: a derive would ask `S` to be `Copy` too.
impl<S, F: Copy, C: Copy> Clone for TabActions<S, F, C> { fn clone(&self) -> Self { *self } }
impl<S, F: Copy, C: Copy> Copy for TabActions<S, F, C> {}
impl<S, F: TabAction<S>, C: TabAction<S>> TabActions<S, F, C> {
    pub const fn new(on_select: F, on_close: C) -> Self { TabActions { on_select, on_close, _s: PhantomData } }
}

/// Jewel's `TabStrip`: `tabs` in a row that scrolls sideways, `selected` selected, drawn in `style`
/// (`theme.tab.default` or `theme.tab.editor`) with `scrollbar` over its top.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn tab_strip<S: HasIx + HasScrolls, F: TabAction<S>, C: TabAction<S>>(s: &S, cx: &Cx<S>, t: &Theme, icons: &Icons, scale: f32, keys: TabStripKeys,
                                        kind: TabKind, style: &TabStyle, scrollbar: &ScrollbarStyle, tabs: &[TabItem],
                                        selected: usize, actions: TabActions<S, F, C>) -> El {
    // Where each tab sits in the strip's row, measured from the row's start, and how wide the
    // strip is, from the last layout. The row scrolls with its tabs, so a scroll moves neither, and
    // how far to scroll to show a tab is worked out from the offset when it is needed.
    let strip = cx.layout(&keys.area);
    let row_at = cx.layout(&keys.content);
    let spans: Vec<Option<(f32, f32)>> = tabs.iter().map(|tab| {
        let (row_at, r) = (row_at?, cx.layout(&tab.key)?);
        Some((r[0] - row_at[0], r[2]))
    }).collect();
    let width = strip.map_or(0.0, |st| st[2]);
    let area_key = keys.area.clone();
    let reveal_area = area_key.clone();
    let reveal = move |st: &S, span: Option<(f32, f32)>| -> Option<f32> {
        let (start, w) = span?;
        let offset = st.scrolls().offset(&reveal_area);
        if start < offset { Some(start) } else if start + w > offset + width { Some(start + w - width) } else { None }
    };
    let content_key = keys.content.clone();
    let reveal = std::rc::Rc::new(reveal);
    let mut content = row().h(style.metrics.tab_height);
    for (i, tab) in tabs.iter().enumerate() {
        let span = spans[i];
        let shows_reveal = reveal.clone();
        let shows = move |st: &S| shows_reveal(st, span);
        // Jewel's `LaunchedEffect` on the selected tab's coordinates: the selected tab is scrolled
        // into view once it is laid out, however it came to be selected, the app's own state
        // included, and again when it moves in its row (a tab before it closes). A marker keyed by
        // the tab and its place in the row reports its first layout. A view built before the layout
        // has caught up sees the tab's old place, so the marker takes a new key, and reports again,
        // once the place it knows changes: a tab selected from the start, or one that moves, is
        // shown from where it really is. A scroll moves the marker but not the tab's place in its
        // row, so the strip stays where the user scrolls it.
        let marker = (i == selected).then(|| {
            let tab_key = tab.key.clone();
            let place = span.map_or("?".into(), |(x, w)| format!("{}+{}", x.round(), w.round()));
            let (area_key, content_key, reveal) = (area_key.clone(), content_key.clone(), reveal.clone());
            el().key(format!("{tab_key}#shown@{place}")).a11y_hidden()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .on_layout_tx(move |st: &mut S, _, tx| {
                    let Some(at) = span else { return };
                    // Within half a point, as Rune reports layout: a scroll can shift the span's
                    // arithmetic by a rounding error, and that is not the tab moving.
                    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
                    if st.scrolls().revealed(&area_key).is_some_and(|(k, (x, w))| k == tab_key && near(x, at.0) && near(w, at.1)) { return }
                    st.scrolls().set_revealed(&area_key, tab_key.clone(), at);
                    if let Some(x) = reveal(st, span) { tx.instant(); tx.scroll_to_x(content_key.as_str(), x) }
                })
        });
        content = content.child(tab_el(s, t, icons, scale, kind, style, tab, i == selected, i, shows, content_key.clone(), actions, marker));
    }
    let scroll_keys = ScrollKeys { container: keys.area.clone(), content: keys.content.clone(), scrollbar: keys.scrollbar.clone() };
    let n = tabs.len();
    // Selects tab `i` and shows it.
    let select_content = content_key.clone();
    let select = std::rc::Rc::new(move |st: &mut S, i: usize, tx: &mut rune::Tx, spans: &[Option<(f32, f32)>]| {
        tx.instant();
        let to = reveal(st, spans.get(i).copied().flatten());
        (actions.on_select)(st, i);
        if let Some(x) = to { tx.scroll_to_x(select_content.as_str(), x) }
    });
    let select_up = select.clone();
    let (down_spans, up_spans) = (spans.clone(), spans);
    // The strip that takes focus lies behind the tabs, not around them: Rune focuses the focusable
    // element around a pressed one, and a press on a Jewel tab leaves focus where it was.
    let focus = el().key(keys.strip.as_str()).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .focusable(n > 0).no_focus_ring()
        .on_key(move |st: &mut S, k, tx| {
            let i = match k.key { Key::Left => (selected + n - 1) % n, Key::Right => (selected + 1) % n, _ => return false };
            select(st, i, tx, &down_spans);
            true
        })
        .on_key_up(move |st: &mut S, k, tx| {
            let i = match k.key { Key::Home => 0, Key::End => n - 1, _ => return false };
            select_up(st, i, tx, &up_spans);
            true
        });
    let area = horizontal_scroll_with_top_bar(s, cx, t, scale, scroll_keys, scrollbar, content).role("presentation").w_full().h_full();
    // As tall as a tab: the strip's height is its row's.
    col().h(style.metrics.tab_height).child(focus).child(area)
}

/// Jewel's `TabImpl`.
#[allow(clippy::too_many_arguments)]
fn tab_el<S: HasIx + HasScrolls, F: TabAction<S>, C: TabAction<S>>(s: &S, t: &Theme, icons: &Icons, scale: f32, kind: TabKind, style: &TabStyle, tab: &TabItem,
                                 selected: bool, index: usize, reveal: impl Fn(&S) -> Option<f32> + 'static, content_key: UiKey,
                                 actions: TabActions<S, F, C>, marker: Option<El>) -> El {
    // A tab is always enabled, and never active: Jewel's `TabStripState` never turns active. The
    // pointer over the close icon is over the tab too, as Compose's nested hover is.
    let st = s.ix().state(&tab.key, true).with_selected(selected);
    let over_close = s.ix().state(&tab.close_key, true).hovered;
    let st = super::ComponentState { active: false, hovered: st.hovered || over_close, ..st };
    let (c, m) = (&style.colors, &style.metrics);
    let content_color = c.content_for(st).unwrap_or(t.content_color);
    let alpha = t.tab.editor.content_alpha.content_for(st);
    // The tab carries the label as its name, as Jewel merges a tab's text into the tab, so the text
    // isn't a node of its own in the accessibility tree (#255).
    let label = text(tab.label.clone()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(content_color.alpha(content_color.a * alpha)).a11y_hidden();
    // Jewel's `SimpleTabContent`: the icon, then the label, in a row that takes the content alpha.
    // The two don't overlap, so the icon's own opacity draws what the row's would.
    let content = match tab.icon {
        Some(key) => row().gap(m.tab_content_spacing).center_y()
            .child(icons.icon_key(key, t.is_dark, 16.0, scale).opacity(alpha)).child(label),
        None => label,
    };
    let mut r = row().key(tab.key.as_str()).role("tab").label(tab.label.clone()).h(m.tab_height)
        .pl(m.tab_padding.start).pt(m.tab_padding.top).pr(m.tab_padding.end).pb(m.tab_padding.bottom).gap(m.close_content_gap).center_y()
        .child(content);
    if let Some(bg) = c.background_for(st) { r = r.fill(bg); }
    if let Some(line) = c.underline_for(st) {
        let h = m.underline_thickness;
        r = r.child(el().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(h).radius(h / 2.0).fill(line));
    }
    let shows_close = match kind { TabKind::Default => tab.closable, TabKind::Editor => tab.closable && (st.hovered || selected) };
    if shows_close {
        let close_state = s.ix().state(&tab.close_key, true);
        let hints = IconHints::int_ui(t.is_dark);
        let path = pick(icons, &hints, style.icons.close.new_ui_path, &[stateful_suffix(close_state)], 16.0, scale);
        // A button named "Close tab" in the accessibility tree, as Jewel's (TabImpl), which Tab
        // doesn't stop at: it isn't focusable (#253).
        let close = super::interactive::<S>(el().key(tab.close_key.as_str()).role("button").label(t.texts.close_tab.clone()).size(16.0, 16.0)
            .child(icons.icon(&path, t.is_dark, 16.0, scale)), tab.close_key.clone(), true)
            .on_press(move |st: &mut S, tx: &mut rune::Tx| { tx.instant(); (actions.on_close)(st, index) });
        r = r.child(close);
    } else if tab.closable {
        r = r.child(el().size(16.0, 16.0));
    }
    if let Some(m) = marker { r = r.child(m); }
    let r = super::interactive::<S>(r.no_focus_ring(), tab.key.clone(), true);
    r.pointer_buttons([rune::PointerButton::Middle]).on_press(move |st: &mut S, tx: &mut rune::Tx| {
        tx.instant();
        // Jewel's `onPointerEvent(Release)`: the middle button closes the tab, closable or not,
        // and doesn't select it, since `selectable` takes only the primary button.
        if tx.button() == rune::PointerButton::Middle {
            (actions.on_close)(st, index);
            return;
        }
        let to = reveal(st);
        (actions.on_select)(st, index);
        if let Some(x) = to { tx.scroll_to_x(content_key.as_str(), x) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use crate::ruwel::theme::{ScrollbarPlatform, TrackClickBehavior, VisibilityKind};
    use crate::ruwel::{Ix, Scrolls};
    use rune::{Env, Runtime};

    struct St { ix: Ix, icons: Icons, scrolls: Scrolls, tabs: Vec<TabItem>, selected: usize, closed: Vec<usize> }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    impl HasScrolls for St { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

    const KEYS: TabStripKeys = TabStripKeys { strip: crate::ruwel::UiKey::lit("t"), area: crate::ruwel::UiKey::lit("t_area"), content: crate::ruwel::UiKey::lit("t_row"), scrollbar: crate::ruwel::UiKey::lit("t_bar") };
    macro_rules! tab { ($k:literal) => { TabItem { key: UiKey::lit($k), close_key: UiKey::lit(concat!($k, "_close")), label: Label::Borrowed($k), icon: None, closable: true } }; }
    const TABS: [TabItem; 6] = [tab!("Tab 1"), tab!("Tab 2"), tab!("Tab 3"), tab!("Tab 4"), tab!("Tab 5"), tab!("Tab 6")];

    fn view(s: &St, cx: &mut Cx<St>) -> El {
        let scale = cx.env().scale;
        let t = Theme::light();
        let bar = t.scrollbar.tab_strip_style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
        let actions = TabActions::new(|s: &mut St, i| s.selected = i, |s: &mut St, i| s.closed.push(i));
        col().child(tab_strip(s, cx, &t, &s.icons, scale, KEYS, TabKind::Default, &t.tab.default, &bar, &s.tabs, s.selected, actions).w(300.0))
    }

    fn strip(selected: usize) -> Runtime<St> { strip_of(TABS.to_vec(), selected) }
    fn strip_of(tabs: Vec<TabItem>, selected: usize) -> Runtime<St> {
        let st = St { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), scrolls: Scrolls::default(), tabs, selected, closed: vec![] };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (400.0, 100.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }

    /// The padding above and below a tab's content moves it inside the tab, whose height stays (#21).
    #[test]
    fn a_tab_has_the_themes_padding_above_and_below() {
        fn padded(s: &St, cx: &mut Cx<St>) -> El {
            let mut t = Theme::light();
            (t.tab.default.metrics.tab_padding.top, t.tab.default.metrics.tab_padding.bottom) = (12.0, 2.0);
            let bar = t.scrollbar.tab_strip_style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
            let actions = TabActions::new(|_: &mut St, _| {}, |_: &mut St, _| {});
            col().child(tab_strip(s, cx, &t, &s.icons, 2.0, KEYS, TabKind::Default, &t.tab.default, &bar, &s.tabs, s.selected, actions).w(300.0))
        }
        let place = |view: fn(&St, &mut Cx<St>) -> El| {
            let st = St { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), scrolls: Scrolls::default(), tabs: TABS.to_vec(), selected: 0, closed: vec![] };
            let mut rt = crate::ruwel::fonts::runtime(st, view, (400.0, 100.0), Env::new(false, 2.0));
            settle(&mut rt);
            (rt.find("Tab 1").unwrap().1, rt.find("Tab 1_close").unwrap().1)
        };
        let ((tab, close), (same_tab, moved)) = (place(view), place(padded));
        assert_eq!((same_tab, moved), (tab, close + 5.0));
    }

    /// Tab strips built from rows, each selecting and closing through closures that capture its row's
    /// index (#442): a click on a tab selects it in its own row only.
    #[test]
    fn actions_capture_their_row() {
        struct Rows { ix: Ix, icons: Icons, scrolls: Scrolls, selected: [usize; 2], closed: [u32; 2] }
        impl HasIx for Rows {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasScrolls for Rows { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
        const ROW_KEYS: [TabStripKeys; 2] = [
            TabStripKeys { strip: crate::ruwel::UiKey::lit("t0"), area: crate::ruwel::UiKey::lit("t0_area"), content: crate::ruwel::UiKey::lit("t0_row"), scrollbar: crate::ruwel::UiKey::lit("t0_bar") },
            TabStripKeys { strip: crate::ruwel::UiKey::lit("t1"), area: crate::ruwel::UiKey::lit("t1_area"), content: crate::ruwel::UiKey::lit("t1_row"), scrollbar: crate::ruwel::UiKey::lit("t1_bar") },
        ];
        const ROW_TABS: [[TabItem; 2]; 2] = [[tab!("A 1"), tab!("A 2")], [tab!("B 1"), tab!("B 2")]];
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let scale = cx.env().scale;
            let t = Theme::light();
            let bar = t.scrollbar.tab_strip_style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
            let mut root = col().gap(8.0);
            for (r, keys) in ROW_KEYS.into_iter().enumerate() {
                let actions = TabActions::new(move |s: &mut Rows, i| s.selected[r] = i, move |s: &mut Rows, _| s.closed[r] += 1);
                root = root.child(tab_strip(s, cx, &t, &s.icons, scale, keys, TabKind::Default, &t.tab.default, &bar, &ROW_TABS[r], s.selected[r], actions).w(300.0));
            }
            root
        }
        let st = Rows { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), scrolls: Scrolls::default(), selected: [0; 2], closed: [0; 2] };
        let mut rt = crate::ruwel::fonts::runtime(st, rows_view, (400.0, 160.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("B 2").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.3); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.selected, [0, 1]);
    }

    fn offset(rt: &Runtime<St>) -> f32 { rt.state.scrolls.offset(KEYS.area) }
    /// The selected tab's span in the strip's viewport, as `[start, end]`.
    fn shown(rt: &Runtime<St>) -> [f32; 2] {
        let rect = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).expect(key);
        let (area, tab) = (rect(&KEYS.area), rect(&rt.state.tabs[rt.state.selected].key));
        [tab[0] - area[0], tab[0] + tab[2] - area[0] - area[2]]
    }

    /// Clicks the middle button at the centre of the element keyed `key`.
    fn middle_click(rt: &mut Runtime<St>, key: &str) {
        let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).expect(key);
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y);
        rt.button_down(x, y, rune::PointerButton::Middle);
        rt.button_up(x, y, rune::PointerButton::Middle);
        settle(rt);
    }

    /// As Jewel merges a tab's text into the tab (#255): in the accessibility tree a tab holds its
    /// close button and no text node of its own; the tab carries the label as its name.
    #[test]
    fn a_tab_holds_no_text_node_of_its_own() {
        fn find<'a>(n: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
            if n["key"] == key { return Some(n) }
            n["children"].as_array()?.iter().find_map(|c| find(c, key))
        }
        let rt = strip(0);
        let tree = rt.accessibility_value();
        let tab = find(&tree, "Tab 2").expect("Tab 2 in the tree");
        assert_eq!(tab["name"], "Tab 2");
        let kids: Vec<_> = tab["children"].as_array().map(|c| c.iter().map(|k| k["role"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
        assert_eq!(kids, ["button"], "{tab}");
    }

    /// As Jewel's (#253): a tab's close icon is a button named "Close tab" in the accessibility
    /// tree, and it isn't focusable, so Tab doesn't stop at it.
    #[test]
    fn the_close_icon_is_a_button_that_tab_skips() {
        let rt = strip(0);
        let close = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("Tab 2_close")).expect("close icon");
        assert_eq!((close.role, close.label.as_deref(), close.focusable), ("button", Some("Close tab"), false));
    }

    /// As Jewel's tab, a middle click asks to close the tab, closable or not, and doesn't select it.
    #[test]
    fn a_middle_click_closes_a_tab_without_selecting_it() {
        let fixed = TabItem { closable: false, ..tab!("Fixed") };
        let mut rt = strip_of(vec![tab!("Tab 1"), tab!("Tab 2"), fixed], 0);
        middle_click(&mut rt, "Tab 2");
        assert_eq!((rt.state.closed.clone(), rt.state.selected), (vec![1], 0));
        middle_click(&mut rt, "Fixed");
        assert_eq!((rt.state.closed.clone(), rt.state.selected), (vec![1, 2], 0), "a tab that can't be closed asks too");
    }

    /// A middle click on the close icon closes the tab once, as the tab's row hears it in Jewel.
    #[test]
    fn a_middle_click_on_the_close_icon_closes_once() {
        let mut rt = strip(0);
        middle_click(&mut rt, "Tab 2_close");
        assert_eq!((rt.state.closed.clone(), rt.state.selected), (vec![1], 0));
    }

    #[test]
    fn an_icon_comes_before_the_label_with_the_content_spacing() {
        use crate::ruwel::icons::AllIconsKeys;
        let plain = TabItem { key: crate::ruwel::UiKey::lit("plain"), close_key: crate::ruwel::UiKey::lit("plain_close"), label: std::borrow::Cow::Borrowed("Same"), icon: None, closable: false };
        let iconed = TabItem { key: crate::ruwel::UiKey::lit("iconed"), icon: Some(AllIconsKeys::General::Settings), close_key: crate::ruwel::UiKey::lit("iconed_close"), ..plain.clone() };
        let rt = strip_of(vec![plain, iconed], 0);
        let rect = |key: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).map(|e| e.rect).expect(key);
        let m = &Theme::light().tab.default.metrics;
        // A 16-point icon and the spacing after it.
        assert_eq!(rect("iconed")[2] - rect("plain")[2], 16.0 + m.tab_content_spacing);
        // The label moves right by as much, the icon taking its place after the padding.
        let label_x = |tab: &str| rt.elements().into_iter()
            .find(|e| e.text.as_deref() == Some("Same") && e.rect[0] >= rect(tab)[0] && e.rect[0] < rect(tab)[0] + rect(tab)[2])
            .map(|e| e.rect[0] - rect(tab)[0]).expect("label");
        assert_eq!(label_x("plain"), m.tab_padding.start);
        assert_eq!(label_x("iconed"), m.tab_padding.start + 16.0 + m.tab_content_spacing);
    }

    #[test]
    fn a_tab_selected_from_the_start_is_scrolled_into_view() {
        let rt = strip(5);
        assert!(offset(&rt) > 0.0, "the strip scrolls to the last tab");
        let [start, past_end] = shown(&rt);
        assert!(start >= 0.0 && past_end <= 0.5, "the last tab shows whole: {start}, {past_end}");
    }

    #[test]
    fn a_selection_changed_from_outside_is_scrolled_into_view_once() {
        let mut rt = strip(0);
        assert_eq!(offset(&rt), 0.0);
        rt.update(|s, _| s.selected = 5);
        settle(&mut rt);
        assert!(shown(&rt)[1] <= 0.5, "the newly selected last tab shows whole");
        // Scrolling the strip by hand afterwards keeps it where the user put it.
        rt.update(|_, tx| { tx.instant(); tx.scroll_to_x(KEYS.content, 0.0) });
        settle(&mut rt);
        assert_eq!(offset(&rt), 0.0, "the strip does not jump back to the selected tab");
    }

    #[test]
    fn the_selected_tab_is_shown_again_when_it_moves() {
        let mut rt = strip(5);
        rt.update(|_, tx| { tx.instant(); tx.scroll_to_x(KEYS.content, 0.0) });
        settle(&mut rt);
        assert_eq!(offset(&rt), 0.0);
        // The first tab closes: the selected one moves along its row, and is shown again.
        rt.update(|s, _| { s.tabs.remove(0); s.selected = 4 });
        // The tabs after the closed one slide to their new places on a layout spring.
        for _ in 0..60 { rt.frame(1.0 / 60.0); }
        assert!(offset(&rt) > 0.0, "the strip scrolls to the moved tab");
        assert!(shown(&rt)[1] <= 0.5, "the moved tab shows whole: {:?}", shown(&rt));
    }

    /// A tab strip built from the app's open documents (#585): the strip's keys come from a window
    /// id, and each tab's key, close key and label from a document, all at run time. End selects the
    /// last document's tab and scrolls it into view, and its close icon closes it.
    #[test]
    fn a_strip_of_open_documents() {
        struct Doc { id: u32, name: String }
        struct Win { ix: Ix, icons: Icons, scrolls: Scrolls, window: u32, docs: Vec<Doc>, selected: usize }
        impl HasIx for Win {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        impl HasScrolls for Win { fn scrolls(&self) -> &Scrolls { &self.scrolls } }
        fn keys(w: u32) -> TabStripKeys {
            let k = |p: &str| UiKey::from(format!("win{w}_{p}"));
            TabStripKeys { strip: k("strip"), area: k("area"), content: k("row"), scrollbar: k("bar") }
        }
        fn win_view(s: &Win, cx: &mut Cx<Win>) -> El {
            let scale = cx.env().scale;
            let t = Theme::light();
            let bar = t.scrollbar.tab_strip_style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, TrackClickBehavior::JumpToSpot);
            let tabs: Vec<TabItem> = s.docs.iter().map(|d| TabItem { key: format!("doc{}", d.id).into(), close_key: format!("doc{}_close", d.id).into(),
                label: d.name.clone().into(), icon: None, closable: true }).collect();
            let actions = TabActions::new(|s: &mut Win, i| s.selected = i, |s: &mut Win, i| { s.docs.remove(i); s.selected = s.selected.min(s.docs.len().saturating_sub(1)) });
            col().child(tab_strip(s, cx, &t, &s.icons, scale, keys(s.window), TabKind::Default, &t.tab.default, &bar, &tabs, s.selected, actions).w(200.0))
        }
        let docs = (1..=8).map(|id| Doc { id, name: format!("Document {id}.md") }).collect();
        let st = Win { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), scrolls: Scrolls::default(), window: 3, docs, selected: 0 };
        let mut rt = crate::ruwel::fonts::runtime(st, win_view, (400.0, 100.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        // The last tab is past the strip's end: End selects it, and the strip scrolls it into view.
        let (x, y) = rt.find("doc1").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.3); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(0.4 + f64::from(i) / 60.0); }
        let end = rune::KeyEvent { key: Key::End, mods: rune::Mods::default() };
        rt.key(end.clone()); rt.key_up(end);
        for i in 0..20 { rt.frame(0.6 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.selected, 7);
        assert!(rt.state.scrolls.offset("win3_area") > 0.0, "the strip scrolled to the last document");
        // Its close icon closes it.
        let (x, y) = rt.find("doc8_close").expect("the selected tab shows its close icon");
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(1.2); rt.pointer_up(x, y);
        for i in 0..6 { rt.frame(1.3 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.docs.len(), 7);
        assert!(rt.state.docs.iter().all(|d| d.id != 8));
    }
}
