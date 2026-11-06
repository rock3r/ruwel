//! Parity fixture: Ruwel's DefaultButton and OutlinedButton (light), the same layout as the Jewel
//! oracle's fixture. `cargo run -- --snap out.png --scene <name> --scale 2` renders it headless.

use rune::{AppSpec, Cx, El, col, row};
use ruwel::{ButtonKind, Flags, HasIx, Ix, Theme, button};

#[derive(Default)]
pub struct State {
    pub ix: Ix,
    pub clicks_ok: u32,
    pub clicks_cancel: u32,
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let t = Theme::LIGHT;
    // Compose leaves focus alone when a press lands on anything that isn't focusable (a disabled
    // button, empty space). Rune blurs on a press with no target before it reads
    // `preserve_focus_on_press`, so the root becomes an inert press target that keeps focus.
    col().w_full().h_full().fill(t.gray(14)).padding(16.0).gap(12.0)
        .on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().gap(8.0)
            .child(button(s, t, "ok", "OK", ButtonKind::Default, true, |s| s.clicks_ok += 1))
            .child(button(s, t, "cancel", "Cancel", ButtonKind::Outlined, true, |s| s.clicks_cancel += 1)))
        .child(row().gap(8.0)
            .child(button(s, t, "ok_disabled", "OK", ButtonKind::Default, false, |_| {}))
            .child(button(s, t, "cancel_disabled", "Cancel", ButtonKind::Outlined, false, |_| {})))
}

fn force(s: &mut State, key: &'static str, f: Flags) { s.ix.forced = Some((key, f)); }

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("normal", |_| {}),
            ("ok_hovered", |s| force(s, "ok", Flags { hovered: true, ..Default::default() })),
            // A mouse press in Jewel also focuses the button, so "pressed" is pressed+hovered+focused.
            ("ok_pressed", |s| force(s, "ok", Flags { hovered: true, pressed: true, focused: true, ..Default::default() })),
            ("cancel_hovered", |s| force(s, "cancel", Flags { hovered: true, ..Default::default() })),
            ("cancel_pressed", |s| force(s, "cancel", Flags { hovered: true, pressed: true, focused: true, ..Default::default() })),
        ],
        ..AppSpec::new("Int UI on Rune", (240.0, 112.0), State::default, view)
    });
}

#[cfg(test)]
mod tests;
