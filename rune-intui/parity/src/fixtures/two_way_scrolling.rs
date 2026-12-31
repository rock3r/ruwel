//! Two-way scrolling: Ruwel's two-way scrollable container in a light half and a dark half. Each half
//! has a container with always visible scrollbars, one whose scrollbars show while it scrolls, and
//! one in the style of Windows and Linux. Below them, all always visible: one whose content is only
//! too tall, one whose content is only too wide once the vertical scrollbar takes its lane, and one
//! in a right-to-left layout. The same layout and keys as the Jewel oracle's
//! `TwoWayScrollingFixture.kt`, with a press on a macOS track that jumps to the spot in the light half
//! and pages in the dark one. Scenarios: `scenarios/two_way_scrolling/`.
use super::Spec;
use rune::{Cx, Direction, El, col, row, text};
use ruwel::theme::{ScrollbarPlatform, ScrollbarStyle, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, Ix, Scrolls, Theme, TwoWayScrollKeys, UiKey, two_way_scrollable_container};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub scrolls: Scrolls }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

/// A container over eight rows of 24 pt with a column for each of `cells`, `cells.1` wide.
fn grid(s: &State, cx: &Cx<State>, t: &Theme, key: String, style: &ScrollbarStyle, (w, h): (f32, f32), cells: (usize, f32)) -> El {
    let mut content = col().dir(Direction::Ltr);
    for r in 1..=8 {
        content = content.child(row().children((1..=cells.0).map(|c| {
            // A keyed cell named by its text, as the oracle tags the text's own node, which has no role.
            let label = format!("{r}, {c}");
            row().key(format!("{key}_{r}_{c}")).label(label.clone()).w(cells.1).h(24.0).pl(8.0).items_start()
                .child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        })));
    }
    let part = |name: &str| UiKey::from(format!("{key}_{name}"));
    let keys = TwoWayScrollKeys { content: part("content"), vertical_scrollbar: part("down"), horizontal_scrollbar: part("across"), container: UiKey::from(key.clone()) };
    two_way_scrollable_container(s, cx, cx.env().scale, keys, style, content).w(w).h(h)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let mut root = col().w_full().h_full();
    for (t, p) in [(Theme::light(), ""), (Theme::dark(), "dark_")] {
        let click = if t.is_dark { TrackClickBehavior::NextPage } else { TrackClickBehavior::JumpToSpot };
        let always = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, click);
        let when = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::WhenScrolling, click);
        let win = t.scrollbar.style(ScrollbarPlatform::WindowsAndLinux, VisibilityKind::WhenScrolling, TrackClickBehavior::JumpToSpot);
        let grid = |name: &str, style, size, cells| grid(s, cx, &t, format!("{p}{name}"), style, size, cells);
        root = root.child(col().w_full().h(256.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
            .child(row().gap(12.0).items_start()
                .child(grid("xy_always", &always, (134.0, 110.0), (4, 60.0)))
                .child(grid("xy_when", &when, (120.0, 96.0), (4, 60.0)))
                .child(grid("xy_win", &win, (120.0, 96.0), (4, 60.0))))
            .child(row().gap(12.0).items_start()
                .child(grid("xy_tall", &always, (134.0, 96.0), (2, 60.0)))
                .child(grid("xy_squeezed", &always, (134.0, 110.0), (2, 65.0)))
                .child(grid("xy_rtl", &always, (134.0, 110.0), (4, 60.0)).dir(Direction::Rtl))));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "two_way_scrolling";
    const SIZE: (f32, f32) = (450.0, 512.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for p in ["", "dark_"] {
            for name in ["always", "when", "win", "tall", "squeezed", "rtl"] {
                let key = format!("{p}xy_{name}");
                let [x, y] = self.scrolls.offsets(key.clone());
                into.insert(format!("{key}_x_offset"), x.into());
                into.insert(format!("{key}_y_offset"), y.into());
            }
        }
    }
}
