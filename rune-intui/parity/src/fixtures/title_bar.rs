//! Title bar: Jewel's title bar (light theme, dark header) with a project-colour gradient and a
//! centred title, the same layout as the Jewel oracle's `TitleBarFixture.kt`. The title bar follows
//! window activation. Scenarios: `scenarios/title_bar/`.

use super::Spec;
use rune::{Color, Cx, El, col, row, text};
use ruwel::{HasIx, Ix, Theme, title_bar, track_window_activation};
use serde_json::{Map, Value};

/// The project colour in the middle of the gradient. The Jewel fixture uses the same value.
pub fn project_color() -> Color { rune::color::hex("#654B40").expect("hex") }

#[derive(Default)]
pub struct State {
    pub ix: Ix,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let bar = title_bar(t, "title_bar", s.ix.window_active, Some(project_color()), |tb| {
        row().w_full().h_full().center()
            .child(row().key("tb_title").label("Ruwel")
                .child(text("Ruwel").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(tb.content)))
    });
    let root = col().w_full().h_full().fill(t.global_colors.panel_background);
    track_window_activation::<State>(root).child(bar)
}

impl Spec for State {
    const NAME: &'static str = "title_bar";
    const SIZE: (f32, f32) = (400.0, 80.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn observe(&self, _into: &mut Map<String, Value>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(rt: &rune::Runtime<State>, key: &str) -> Color {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap_or_else(|| panic!("no {key}")).fill
    }

    fn title_colour(rt: &rune::Runtime<State>) -> Option<Color> {
        rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Ruwel")).and_then(|e| e.text_color)
    }

    /// The scenario through Rune's `Runtime`: the bar takes the inactive background while another
    /// window has the focus, and the active one again after. The title keeps the content colour.
    #[test]
    fn the_title_bar_follows_window_activation() {
        let c = Theme::light().title_bar.colors;
        let sc: Value = serde_json::from_str(include_str!("../../../../scenarios/title_bar/inactive_window.json")).unwrap();
        let mut rt = crate::tests::runtime::<State>();
        let mut seen = vec![];
        for step in sc["steps"].as_array().unwrap() {
            rt.window_focus(crate::tests::window_active(step));
            crate::tests::settle(&mut rt);
            seen.push((rt.state.ix.window_active, fill(&rt, "title_bar"), title_colour(&rt)));
        }
        let content = Some(c.content);
        assert_eq!(seen, [(true, c.background, content), (false, c.inactive_background, content), (true, c.background, content)]);
        assert_ne!(c.background, c.inactive_background);
    }
}
