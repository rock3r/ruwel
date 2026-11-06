//! Int UI palettes (Jewel's `DefaultColorPalette.Light` / `.Dark`) and shared text metrics.
use rune::{Color, Family, TextStyle};

fn c(hex: &str) -> Color { rune::color::hex(hex).expect("valid hex") }

const LIGHT_GRAY: [&str; 14] = ["#000000", "#27282E", "#383A42", "#494B57", "#5A5D6B", "#6C707E", "#818594",
    "#A8ADBD", "#C9CCD6", "#D3D5DB", "#DFE1E5", "#EBECF0", "#F7F8FA", "#FFFFFF"];
const LIGHT_BLUE: [&str; 13] = ["#2E55A3", "#315FBD", "#3369D6", "#3574F0", "#4682FA", "#588CF3", "#709CF5",
    "#88ADF7", "#A0BDF8", "#C2D6FC", "#D4E2FF", "#EDF3FF", "#F5F8FE"];
const DARK_GRAY: [&str; 14] = ["#1E1F22", "#2B2D30", "#393B40", "#43454A", "#4E5157", "#5A5D63", "#6F737A",
    "#868A91", "#9DA0A8", "#B4B8BF", "#CED0D6", "#DFE1E5", "#F0F1F2", "#FFFFFF"];
const DARK_BLUE: [&str; 13] = ["#25324D", "#2E436E", "#35538F", "#375FAD", "#366ACE", "#3574F0", "#467FF2",
    "#548AF7", "#6B9BFA", "#83ACFC", "#99BBFF", "#B5CEFF", "#D1E0FF"];

/// The Int UI theme in use. Ramps are 1-based, like Jewel's `gray(i)` and `blue(i)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Theme { pub dark: bool }

impl Theme {
    pub const LIGHT: Theme = Theme { dark: false };
    pub const DARK: Theme = Theme { dark: true };
    pub fn gray(self, i: usize) -> Color { c(if self.dark { DARK_GRAY[i - 1] } else { LIGHT_GRAY[i - 1] }) }
    pub fn blue(self, i: usize) -> Color { c(if self.dark { DARK_BLUE[i - 1] } else { LIGHT_BLUE[i - 1] }) }
    /// Jewel's globalColors.panelBackground.
    pub fn panel(self) -> Color { if self.dark { self.gray(2) } else { self.gray(13) } }
    /// Jewel's globalColors.text.normal / disabled / info.
    pub fn text(self) -> Color { if self.dark { self.gray(12) } else { self.gray(1) } }
    pub fn text_disabled(self) -> Color { if self.dark { self.gray(6) } else { self.gray(8) } }
    pub fn text_info(self) -> Color { self.gray(7) }
    /// Jewel's globalColors.outlines.focused.
    pub fn focus(self) -> Color { if self.dark { self.blue(6) } else { self.blue(4) } }
}

/// Compose places Inter's baseline 0.5 pt lower than Rune in the same 16 pt line box
/// (LineHeightStyle vs Rune's centring). Measured by the parity tool; the real fix is a
/// leading-distribution option on Rune's TextStyle.
pub const BASELINE_SHIM: f32 = 0.5;

/// Jewel's default text style: Inter 13 sp, 16 sp line.
pub const BODY: TextStyle = TextStyle { size: 13.0, weight: 400.0, family: Family::Sans, line_height: 16.0,
    ..TextStyle::new(13.0, 400.0) };
