//! Scroll indicators: Ruwel's scroll indicator, drawn over content that already scrolls, in a light half
//! and a dark half. Each half has a column with an always visible indicator, one whose indicator shows
//! while it scrolls and one in the style of Windows and Linux; an always visible one in a right-to-left
//! layout, one on a lazy list that shows while it scrolls and a disabled one; two rows that scroll
//! sideways, the second right to left; and a column whose content fits. The same layout and keys as the
//! Jewel oracle's `ScrollIndicatorsFixture.kt`, with a press on a macOS track that jumps to the spot in the
//! light half and pages in the dark one. Scenarios: `scenarios/scroll_indicators/`.
use super::Spec;
use rune::{Cx, Direction, El, ScrollSpec, col, row, text};
use ruwel::theme::{ScrollbarPlatform, ScrollbarStyle, TrackClickBehavior, VisibilityKind};
use ruwel::{HasIx, HasScrolls, IndicatorOptions, Ix, Orientation, ScrollKeys, Scrolls, Theme, UiKey, scroll_indicator};
use serde_json::{Map, Value};

#[derive(Default)]
pub struct State { pub ix: Ix, pub scrolls: Scrolls }
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

/// A keyed cell named by its text, as the oracle tags the text's own node, which has no role.
fn cell(t: &Theme, key: String, label: String) -> El {
    row().key(key).label(label.clone()).h(24.0).pl(8.0).items_start().child(text(label).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
}

pub fn keys(key: &str) -> ScrollKeys {
    ScrollKeys { container: UiKey::from(key.to_owned()), content: UiKey::from(format!("{key}_viewport")), scrollbar: UiKey::from(format!("{key}_scrollbar")) }
}

/// Rows of 24 pt.
pub fn rows(t: &Theme, key: &str, count: usize) -> El {
    col().dir(Direction::Ltr).children((1..=count).map(|n| cell(t, format!("{key}_row_{n}"), format!("Row {n}")).w_full().shrink_by(0.0)))
}

/// Ten of the same rows in a virtual list.
fn lazy(t: &Theme, key: &str) -> El {
    let (t, prefix) = (t.clone(), key.to_owned());
    let slot = prefix.clone();
    col().growth(rune::GrowthSpec::default()).virtual_rows(10, 24.0, move |_: &State, i| format!("{slot}_row_{}", i + 1).into(),
        move |_: &State, i| cell(&t, format!("{prefix}_row_{}", i + 1), format!("Row {}", i + 1)).w_full())
}

/// Two rows of six cells.
fn across(t: &Theme, key: &str) -> El {
    col().dir(Direction::Ltr).shrink_by(0.0).children((1..=2).map(|r|
        row().children((1..=6).map(|c| cell(t, format!("{key}_{r}_{c}"), format!("{r}, {c}")).w(67.0).shrink_by(0.0)))))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    let mut root = col().w_full().h_full();
    for (t, p) in [(Theme::light(), ""), (Theme::dark(), "dark_")] {
        let click = if t.is_dark { TrackClickBehavior::NextPage } else { TrackClickBehavior::JumpToSpot };
        let always = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::AlwaysVisible, click);
        let when = t.scrollbar.style(ScrollbarPlatform::MacOs, VisibilityKind::WhenScrolling, click);
        let win = t.scrollbar.style(ScrollbarPlatform::WindowsAndLinux, VisibilityKind::WhenScrolling, TrackClickBehavior::JumpToSpot);
        let on = |name: &str, style: &ScrollbarStyle, options: IndicatorOptions, content: &dyn Fn(&str) -> El, w: f32, h: f32| {
            let key = format!("{p}{name}");
            let viewport = match options.orientation { Orientation::Vertical => col().scroll(ScrollSpec::default()), Orientation::Horizontal => row().scroll_x() };
            scroll_indicator(s, cx, scale, keys(&key), style, options, viewport, content(&key)).w(w).h(h)
        };
        let plain = IndicatorOptions::default();
        let sideways = IndicatorOptions { orientation: Orientation::Horizontal, ..plain };
        let ten = |key: &str| rows(&t, key, 10);
        root = root.child(col().w_full().h(302.0).fill(t.global_colors.panel_background).padding(12.0).gap(12.0)
            .child(row().gap(12.0).items_start()
                .child(on("si_always", &always, plain, &ten, 134.0, 96.0))
                .child(on("si_when", &when, plain, &ten, 120.0, 96.0))
                .child(on("si_win", &win, plain, &ten, 120.0, 96.0)))
            .child(row().gap(12.0).items_start()
                .child(on("si_rtl", &always, plain, &ten, 134.0, 96.0).dir(Direction::Rtl))
                .child(on("si_lazy", &when, plain, &|key| lazy(&t, key), 120.0, 96.0))
                .child(on("si_off", &always, IndicatorOptions { enabled: false, ..plain }, &ten, 120.0, 96.0)))
            .child(row().gap(12.0).items_start()
                .child(on("si_across", &always, sideways, &|key| across(&t, key), 134.0, 62.0))
                .child(on("si_across_rtl", &always, sideways, &|key| across(&t, key), 134.0, 62.0).dir(Direction::Rtl))
                .child(on("si_fits", &always, plain, &|key| rows(&t, key, 2), 120.0, 62.0))));
    }
    root
}

impl Spec for State {
    const NAME: &'static str = "scroll_indicators";
    const SIZE: (f32, f32) = (436.0, 604.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        for p in ["", "dark_"] {
            for name in ["always", "when", "win", "rtl", "lazy", "off", "across", "across_rtl", "fits"] {
                let key = format!("{p}si_{name}");
                into.insert(format!("{key}_offset"), self.scrolls.indicator_offset(key).into());
            }
        }
    }
}
