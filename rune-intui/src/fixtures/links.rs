//! Links: Ruwel's external link and link in a light block and a dark block, each with an external
//! link, a link and a disabled external link, the same layout and keys as the Jewel oracle's
//! `LinksFixture.kt`. Scenarios: `scenarios/links/`.

use super::Spec;
use rune::{Cx, El, col, row};
use ruwel::{ComponentState, HasIx, Icons, Ix, Theme, external_link, link};
use serde_json::{Map, Value};
use std::sync::Arc;

pub struct State {
    pub ix: Ix,
    pub icons: Icons,
    /// Activations of the external links and of the links, in both blocks.
    pub opened: u32,
    pub clicked: u32,
}
impl Default for State {
    fn default() -> Self { State { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), opened: 0, clicked: 0 } }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// One theme's block: an external link, a link and a disabled external link.
fn block(s: &State, dark: bool, scale: f32) -> El {
    let t = &if dark { Theme::dark() } else { Theme::light() };
    let k = |key: &'static str, dark_key: &'static str| if dark { dark_key } else { key };
    row().w_full().h(48.0).fill(t.global_colors.panel_background).padding(12.0).gap(16.0).center_y()
        .child(external_link(s, t, &s.icons, scale, k("xl", "dark_xl"), "Docs", true, |s: &mut State| s.opened += 1))
        .child(link(s, t, scale, k("lnk", "dark_lnk"), "Website", true, |s: &mut State| s.clicked += 1))
        .child(external_link(s, t, &s.icons, scale, k("xl_off", "dark_xl_off"), "Offline", false, |_| {}))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let scale = cx.env().scale;
    // As in the buttons fixture: a press on a disabled control or on empty space keeps focus.
    col().w_full().h_full().role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(block(s, false, scale)).child(block(s, true, scale))
}

fn force(s: &mut State, key: &'static str, f: ComponentState) { s.ix.forced = Some((key.into(), f)); }
fn hovered() -> ComponentState { ComponentState { hovered: true, ..Default::default() } }
/// A Jewel press also focuses the link.
fn pressed() -> ComponentState { ComponentState { hovered: true, pressed: true, focused: true, ..Default::default() } }

impl Spec for State {
    const NAME: &'static str = "links";
    const SIZE: (f32, f32) = (320.0, 96.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[
        ("normal", |_| {}),
        ("xl_hovered", |s| force(s, "xl", hovered())),
        ("xl_pressed", |s| force(s, "xl", pressed())),
        ("lnk_hovered", |s| force(s, "lnk", hovered())),
        ("dark_xl_hovered", |s| force(s, "dark_xl", hovered())),
        ("dark_xl_pressed", |s| force(s, "dark_xl", pressed())),
    ];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, into: &mut Map<String, Value>) {
        into.insert("opened".into(), self.opened.into());
        into.insert("clicked".into(), self.clicked.into());
    }
}

