//! Geometry of the checkbox and radio button icons, which Ruwel draws as shapes.
//!
//! Jewel draws these controls with the IntelliJ Platform's `checkBox*.svg` and `radio*.svg` icons, so
//! the values below are SVG geometry, not styling: Jewel has no setting for them and they are not in
//! the styling dump. They live here so that component code has no literals. Coordinates are in the
//! 24 dp icon cell (`checkboxSize`, `radioButtonSize`) unless a comment says otherwise.

/// The box and circle outline stroke.
pub const BORDER_WIDTH: f32 = 1.0;
/// `checkBoxSelected.svg`: the check mark, `M8 12.5 L11 15.5 L16.5 9`, relative to the 16 dp box
/// that starts at (4, 4).
pub const CHECK_MARK: [[f32; 2]; 3] = [[4.0, 8.5], [7.0, 11.5], [12.5, 5.0]];
/// The check mark's stroke, with round caps.
pub const CHECK_MARK_WIDTH: f32 = 2.0;
/// `radio.svg`: the outer diameter of the circle.
pub const RADIO_DIAMETER: f32 = 16.0;
/// `radioSelected.svg`: the diameter of the dot.
pub const RADIO_DOT: f32 = 6.0;
