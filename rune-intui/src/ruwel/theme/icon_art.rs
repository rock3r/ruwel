//! Geometry of the checkbox and radio button icons, which Ruwel draws as shapes.
//!
//! Jewel draws these controls with the IntelliJ Platform's `checkBox*.svg` and `radio*.svg` icons, so
//! the values below are SVG geometry, not styling: Jewel has no setting for them and they are not in
//! the styling dump. They live here so that component code has no literals. Coordinates are in the
//! 24 dp icon cell (`checkboxSize`, `radioButtonSize`) unless a comment says otherwise.
//!
//! An SVG stroke is centred on its shape's edge, while Ruwel draws a border inside its box. So every
//! size below is the outer size, the shape's size plus one stroke width, with the border inside it.

/// The box and circle outline stroke.
pub const BORDER_WIDTH: f32 = 1.0;
/// The stroke of a focused box or circle, and of the separate focus ring (`stroke-width="2"`).
pub const FOCUS_WIDTH: f32 = 2.0;
/// `checkBox.svg`: the box, `x="4.5" width="15" rx="2.5"` with a 1 dp stroke, so 16 dp across
/// from 4 to 20, with a 3 dp outer corner.
pub const CHECKBOX_BOX: f32 = 16.0;
pub const CHECKBOX_CORNER: f32 = 3.0;
/// `checkBoxFocused.svg`: the unchecked focused box, `x="4" width="16" rx="3"` with a 2 dp stroke,
/// so 18 dp across from 3 to 21, with a 4 dp outer corner.
pub const CHECKBOX_FOCUSED_BOX: f32 = 18.0;
pub const CHECKBOX_FOCUSED_CORNER: f32 = 4.0;
/// `checkBoxSelectedFocused.svg`: the focus ring around the checked box, `x="2" width="20" rx="4.5"`
/// with a 2 dp stroke, so 22 dp across from 1 to 23, with a 5.5 dp outer corner. Ruwel draws it as an
/// element of its own: an `outline` on the box would take the box's 3 dp corner plus its offset and
/// width, a 6 dp outer corner.
pub const CHECKBOX_RING: f32 = 22.0;
pub const CHECKBOX_RING_CORNER: f32 = 5.5;
/// `checkBoxSelected.svg`: the check mark, `M8 12.5 L11 15.5 L16.5 9`, relative to the 16 dp box
/// that starts at (4, 4).
pub const CHECK_MARK: [[f32; 2]; 3] = [[4.0, 8.5], [7.0, 11.5], [12.5, 5.0]];
/// The check mark's stroke, with round caps.
pub const CHECK_MARK_WIDTH: f32 = 2.0;
/// `radio.svg`: the circle, `r="8"` with a 1 dp stroke, so 17 dp across.
pub const RADIO_DIAMETER: f32 = 17.0;
/// `radioFocused.svg`: the unselected focused circle, `r="8.5"` with a 2 dp stroke, so 19 dp across.
pub const RADIO_FOCUSED_DIAMETER: f32 = 19.0;
/// `radioSelected.svg`: the diameter of the dot.
pub const RADIO_DOT: f32 = 6.0;
