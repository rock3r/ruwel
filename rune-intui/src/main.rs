//! Spike: Jewel's Int UI DefaultButton and OutlinedButton (light) on Rune.
//! Values come from Jewel's IntUiButtonStyling.kt and DefaultColorPalette.Light.
//! `cargo run -- --snap out.png --scene <name> --scale 2` renders one parity fixture headless.

use rune::{AppSpec, Color, Cx, El, Family, TextStyle, col, row, text};

fn c(hex: &str) -> Color { rune::color::hex(hex).expect("valid hex") }

/// Int UI light palette, 1-based like Jewel's `gray(i)` / `blue(i)`.
pub fn gray(i: usize) -> Color {
    const G: [&str; 14] = ["#000000", "#27282E", "#383A42", "#494B57", "#5A5D6B", "#6C707E", "#818594",
        "#A8ADBD", "#C9CCD6", "#D3D5DB", "#DFE1E5", "#EBECF0", "#F7F8FA", "#FFFFFF"];
    c(G[i - 1])
}
pub fn blue(i: usize) -> Color {
    const B: [&str; 13] = ["#2E55A3", "#315FBD", "#3369D6", "#3574F0", "#4682FA", "#588CF3", "#709CF5",
        "#88ADF7", "#A0BDF8", "#C2D6FC", "#D4E2FF", "#EDF3FF", "#F5F8FE"];
    c(B[i - 1])
}

/// Jewel's ButtonState flags. Colours resolve exactly like FocusableComponentState.chooseValue
/// (disabled > pressed > hovered > focused > normal), and borders like ButtonColors.borderFor
/// (disabled > focused > pressed > hovered > normal). The two orders differ on purpose in Jewel.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct BState { pub enabled: bool, pub focused: bool, pub pressed: bool, pub hovered: bool }

pub struct ButtonColors {
    pub bg: [Option<Color>; 5], pub content: [Color; 5], pub border: [Color; 5],
    /// Jewel's focusOutlineExpand: Some(1.5) for Default, None (Unspecified) for Outlined.
    pub outline_expand: Option<f32>,
}
const N: usize = 0; const D: usize = 1; const F: usize = 2; const P: usize = 3; const HV: usize = 4;
fn choose(s: BState) -> usize {
    if !s.enabled { D } else if s.pressed { P } else if s.hovered { HV } else if s.focused { F } else { N }
}
fn choose_border(s: BState) -> usize {
    if !s.enabled { D } else if s.focused { F } else if s.pressed { P } else if s.hovered { HV } else { N }
}

pub fn default_colors() -> ButtonColors {
    ButtonColors { // order: normal, disabled, focused, pressed, hovered
        bg: [Some(blue(4)), None, Some(blue(4)), Some(blue(2)), Some(blue(3))],
        content: [gray(14), gray(8), gray(14), gray(14), gray(14)],
        border: [blue(4), gray(11), gray(14), gray(14), blue(4)],
        outline_expand: Some(1.5),
    }
}
pub fn outlined_colors() -> ButtonColors {
    ButtonColors {
        bg: [Some(gray(14)), None, Some(gray(14)), Some(gray(13)), Some(gray(14))],
        content: [gray(1), gray(8), gray(1), gray(1), gray(1)],
        border: [gray(9), gray(11), blue(4), gray(7), gray(8)],
        outline_expand: None,
    }
}

pub const BASELINE_SHIM: f32 = 0.5;

pub const BODY: TextStyle = TextStyle { size: 13.0, weight: 400.0, family: Family::Sans, line_height: 16.0,
    ..TextStyle::new(13.0, 400.0) };

#[derive(Default)]
pub struct State {
    pub hovered: Option<&'static str>,
    /// Real interaction state, driven by Rune input: a pointer held down inside the button
    /// (`on_drag`), and focus (`on_focus_change`, a handler this spike patches into Rune).
    pub pressed: Option<&'static str>,
    pub focused: Option<&'static str>,
    /// A held press whose pointer has left the button. Rune keeps hover until release;
    /// Compose drops it as soon as the pointer leaves, so the port masks hover here.
    pub press_left: Option<&'static str>,
    /// Scenes force pressed/focused flags: Rune's view can't read either today (see report).
    pub forced: Option<(&'static str, BState)>,
    pub clicks_ok: u32,
    pub clicks_cancel: u32,
}

fn button(s: &State, key: &'static str, label: &'static str, colors: ButtonColors, enabled: bool,
          on_click: fn(&mut State)) -> El {
    let st = match s.forced {
        Some((k, f)) if k == key => BState { enabled, ..f },
        _ => BState { enabled, hovered: s.hovered == Some(key) && s.press_left != Some(key), pressed: s.pressed == Some(key), focused: s.focused == Some(key) },
    };
    let (i, bi) = (choose(st), choose_border(st));
    let mut b = row().key(key).role("button").label(label).focusable(enabled).disabled(!enabled)
        .min_w(72.0).min_h(28.0).px(12.0).py(6.0).radius(4.0).border(1.0, colors.border[bi])
        .center().no_focus_ring()
        .on_hover_change(move |s: &mut State, inside, _tx| {
            if inside { s.hovered = Some(key) } else if s.hovered == Some(key) { s.hovered = None }
        })
        // BASELINE_SHIM: Compose places Inter's baseline 0.5 pt lower in the same 16 pt line box
        // (LineHeightStyle proportional trim vs Rune's centring). Measured by the parity tool;
        // the real fix is a leading-distribution option on Rune's TextStyle.
        .child(text(label).font(BODY).color(colors.content[i]).offset(0.0, BASELINE_SHIM));
    if st.focused && enabled {
        // Jewel: 2 dp stroke, Stroke.Alignment.Center on the shape grown by `expand`.
        let e = colors.outline_expand.unwrap_or(0.0);
        b = b.outline(2.0, e - 1.0, blue(4));
    }
    if let Some(bg) = colors.bg[i] { b = b.fill(bg); }
    if enabled {
        b = b.on_press(on_click)
            .on_key(move |s: &mut State, ev, tx| {
                // Compose activates the focused button on Enter; Rune sends Return to the window's
                // default button (AppKit), so the port claims it. Auto-repeat must not re-click.
                if !matches!(ev.key, rune::Key::Enter) { return false; }
                if !tx.key_repeat() { on_click(s); }
                true
            })
            // Compose: pressed while the pointer is down inside; leaving cancels the press.
            .on_drag(move |s: &mut State, d, _tx| {
                let inside = d.x >= 0.0 && d.y >= 0.0 && d.x <= d.w && d.y <= d.h;
                s.pressed = match d.phase { rune::Phase::Up => None, _ if inside => Some(key), _ => None };
                s.press_left = (d.phase != rune::Phase::Up && !inside).then_some(key);
            })
            .on_focus_change(move |s: &mut State, focused, _tx| {
                if focused { s.focused = Some(key) } else if s.focused == Some(key) { s.focused = None }
            });
    }
    b
}

pub fn view(s: &State, _cx: &mut Cx<State>) -> El {
    // Compose leaves focus alone when a press lands on anything that isn't focusable (a disabled
    // button, empty space). Rune blurs on a press with no target before it reads
    // `preserve_focus_on_press`, so the root becomes an inert press target that keeps focus.
    col().w_full().h_full().fill(gray(14)).padding(16.0).gap(12.0)
        .on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .child(row().gap(8.0)
            .child(button(s, "ok", "OK", default_colors(), true, |s| s.clicks_ok += 1))
            .child(button(s, "cancel", "Cancel", outlined_colors(), true, |s| s.clicks_cancel += 1)))
        .child(row().gap(8.0)
            .child(button(s, "ok_disabled", "OK", default_colors(), false, |_| {}))
            .child(button(s, "cancel_disabled", "Cancel", outlined_colors(), false, |_| {})))
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("normal", |_| {}),
            ("ok_hovered", |s| s.forced = Some(("ok", BState { hovered: true, ..Default::default() }))),
            // A mouse press in Jewel also focuses the button, so "pressed" is pressed+hovered+focused.
            ("ok_pressed", |s| s.forced = Some(("ok", BState { hovered: true, pressed: true, focused: true, ..Default::default() }))),
            ("cancel_hovered", |s| s.forced = Some(("cancel", BState { hovered: true, ..Default::default() }))),
            ("cancel_pressed", |s| s.forced = Some(("cancel", BState { hovered: true, pressed: true, focused: true, ..Default::default() }))),
        ],
        ..AppSpec::new("Int UI on Rune", (240.0, 112.0), State::default, view)
    });
}

#[cfg(test)]
mod tests;
