//! The speed search's styles: Jewel's `SearchTextFieldStyle` (the search field), `SpeedSearchStyle`
//! (the input a speed search shows over its list) and `SearchMatchStyle` (the highlight of a match),
//! as int-ui-standalone 0.42.0-263.7307.200 gives them (`IntUiSearchTextFieldStyling.kt`,
//! `IntUiSpeedSearchStyling.kt`, `IntUiSearchMatchStyling.kt`). The styling dump checks every value.
use super::palette::Palette;
use super::tokens::{CornerSize, IconKey, Padding, tokens};
use rune::Color;

fn hex(s: &str) -> Color { rune::color::hex(s).expect("valid hex") }

tokens! {
    /// Jewel's `SearchTextFieldColors`. `foreground` is `None` for `Color.Unspecified`: the field
    /// then keeps the text field's own content colour.
    pub struct SearchTextFieldColors { foreground: Option<Color>, error: Color }
    /// Jewel's `SearchTextFieldMetrics`: `content_padding` is around the search icon, and
    /// `popup_content_padding` around the search history's list.
    pub struct SearchTextFieldMetrics { content_padding: Padding, popup_content_padding: Padding, space_between_icons: f32 }
    /// Jewel's `SearchTextFieldIcons`.
    pub struct SearchTextFieldIcons { search_icon: IconKey, search_history_icon: IconKey, clear_icon: IconKey }
    /// Jewel's `SearchTextFieldStyle`.
    pub struct SearchTextFieldStyle { colors: SearchTextFieldColors, metrics: SearchTextFieldMetrics, icons: SearchTextFieldIcons }
    /// Jewel's `SpeedSearchColors`. `foreground` is `None` for `Color.Unspecified`.
    pub struct SpeedSearchColors { background: Color, border: Color, foreground: Option<Color>, error: Color }
    /// Jewel's `SpeedSearchMetrics`.
    pub struct SpeedSearchMetrics { content_padding: Padding }
    /// Jewel's `SpeedSearchIcons`.
    pub struct SpeedSearchIcons { magnifying_glass: IconKey }
    /// Jewel's `SpeedSearchStyle`.
    pub struct SpeedSearchStyle { colors: SpeedSearchColors, metrics: SpeedSearchMetrics, icons: SpeedSearchIcons }
    /// Jewel's `SearchMatchColors`: the highlight is a horizontal gradient from `start_background`
    /// to `end_background`, under the match drawn in `foreground`.
    pub struct SearchMatchColors { start_background: Color, end_background: Color, foreground: Color }
    /// Jewel's `SearchMatchMetrics`: the highlight grows by `padding` around the match's glyphs.
    pub struct SearchMatchMetrics { corner_size: CornerSize, padding: Padding }
    /// Jewel's `SearchMatchStyle`.
    pub struct SearchMatchStyle { colors: SearchMatchColors, metrics: SearchMatchMetrics }
}

fn search_icon() -> IconKey { IconKey::new("actions/search.svg", "expui/general/search.svg") }

impl SearchTextFieldStyle {
    /// `SearchTextFieldStyle.light()`: no foreground of its own, and red 4 for an error.
    pub fn light(p: &Palette) -> SearchTextFieldStyle { SearchTextFieldStyle::new(p.red(4)) }
    /// `SearchTextFieldStyle.dark()`: no foreground of its own, and red 7 for an error.
    pub fn dark(p: &Palette) -> SearchTextFieldStyle { SearchTextFieldStyle::new(p.red(7)) }
    fn new(error: Color) -> SearchTextFieldStyle {
        SearchTextFieldStyle {
            colors: SearchTextFieldColors { foreground: None, error },
            metrics: SearchTextFieldMetrics {
                content_padding: Padding::hv(2.0, 0.0), popup_content_padding: Padding::hv(0.0, 2.0), space_between_icons: 6.0,
            },
            icons: SearchTextFieldIcons {
                search_icon: search_icon(),
                search_history_icon: IconKey::new("actions/searchWithHistory.svg", "expui/inline/searchHistory.svg"),
                clear_icon: IconKey::new("actions/close.svg", "expui/general/closeSmall.svg"),
            },
        }
    }
}

impl SpeedSearchStyle {
    /// `SpeedSearchStyle.light()`: a white input with a gray 12 border, and no foreground of its own.
    pub fn light(p: &Palette) -> SpeedSearchStyle {
        SpeedSearchStyle::new(SpeedSearchColors { background: p.gray(14), border: p.gray(12), foreground: None, error: p.red(4) })
    }
    /// `SpeedSearchStyle.dark()`: gray 1 with a gray 3 border, and a gray 12 foreground, which the
    /// light style leaves unspecified.
    pub fn dark(p: &Palette) -> SpeedSearchStyle {
        SpeedSearchStyle::new(SpeedSearchColors { background: p.gray(1), border: p.gray(3), foreground: Some(p.gray(12)), error: p.red(7) })
    }
    fn new(colors: SpeedSearchColors) -> SpeedSearchStyle {
        SpeedSearchStyle { colors, metrics: SpeedSearchMetrics { content_padding: Padding::all(4.0) },
            icons: SpeedSearchIcons { magnifying_glass: search_icon() } }
    }
}

impl SearchMatchStyle {
    /// `SearchMatchStyle.light()`: yellow 7 behind the match, and a foreground that isn't a palette
    /// colour.
    pub fn light(p: &Palette) -> SearchMatchStyle { SearchMatchStyle::new(p.yellow(7), hex("#323232")) }
    /// `SearchMatchStyle.dark()`: yellow 5 behind the match, and black over it.
    pub fn dark(p: &Palette) -> SearchMatchStyle { SearchMatchStyle::new(p.yellow(5), hex("#000000")) }
    fn new(background: Color, foreground: Color) -> SearchMatchStyle {
        SearchMatchStyle {
            colors: SearchMatchColors { start_background: background, end_background: background, foreground },
            metrics: SearchMatchMetrics { corner_size: CornerSize::Dp(2.5), padding: Padding::all(2.0) },
        }
    }
}
