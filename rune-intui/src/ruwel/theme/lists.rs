//! List styles: Jewel's `IntUiSimpleListItemStyling.kt` (int-ui-standalone 0.42.0-263.7307.200),
//! for the rows of a selectable list, and `IntUiLazyTreeStyling.kt` for the rows of a lazy tree.
use super::palette::Palette;
use super::tokens::{CornerSize, IconKey, Padding, tokens};
use rune::Color;

tokens! {
    /// Jewel's `SimpleListItemColors`. `None` is `Color.Unspecified`: the background draws nothing,
    /// and the content takes the content colour around the row.
    pub struct SimpleListItemColors {
        background: Option<Color>, background_active: Option<Color>,
        background_selected: Option<Color>, background_selected_active: Option<Color>,
        content: Option<Color>, content_active: Option<Color>,
        content_selected: Option<Color>, content_selected_active: Option<Color>,
    }
    /// Jewel's `SimpleListItemMetrics`.
    pub struct SimpleListItemMetrics {
        inner_padding: Padding, outer_padding: Padding, selection_background_corner_size: CornerSize, icon_text_gap: f32,
    }
    /// Jewel's `SimpleListItemStyle`.
    pub struct SimpleListItemStyle { colors: SimpleListItemColors, metrics: SimpleListItemMetrics }
    /// Jewel's `LazyTreeMetrics`: a row's indent per level, the gap after a node's chevron, the
    /// row's minimum height, and the paddings and corners of its background.
    pub struct LazyTreeMetrics {
        indent_size: f32, chevron_content_gap: f32, element_min_height: f32, simple_list_item_metrics: SimpleListItemMetrics,
    }
    /// Jewel's `LazyTreeIcons`: a node's chevron, closed and open, and the same while selected.
    pub struct LazyTreeIcons {
        chevron_collapsed: IconKey, chevron_expanded: IconKey, chevron_selected_collapsed: IconKey, chevron_selected_expanded: IconKey,
    }
    /// Jewel's `LazyTreeStyle`.
    pub struct LazyTreeStyle { colors: SimpleListItemColors, metrics: LazyTreeMetrics, icons: LazyTreeIcons }
}

impl SimpleListItemColors {
    /// Jewel's `backgroundFor`: selected and active, selected, active, then the rest. A row is
    /// active while its list has focus.
    pub fn background_for(&self, selected: bool, active: bool) -> Option<Color> {
        match (selected, active) {
            (true, true) => self.background_selected_active,
            (true, false) => self.background_selected,
            (false, true) => self.background_active,
            (false, false) => self.background,
        }
    }
    /// Jewel's `contentFor`, in the same order.
    pub fn content_for(&self, selected: bool, active: bool) -> Option<Color> {
        match (selected, active) {
            (true, true) => self.content_selected_active,
            (true, false) => self.content_selected,
            (false, true) => self.content_active,
            (false, false) => self.content,
        }
    }
    /// `SimpleListItemColors.light()` and `.dark()`: only the selected backgrounds have a colour.
    fn new(selected: Color, selected_active: Color) -> SimpleListItemColors {
        SimpleListItemColors {
            background: None, background_active: None,
            background_selected: Some(selected), background_selected_active: Some(selected_active),
            content: None, content_active: None, content_selected: None, content_selected_active: None,
        }
    }
}

impl SimpleListItemMetrics {
    /// `SimpleListItemMetrics.default()`.
    pub fn default_metrics() -> SimpleListItemMetrics {
        SimpleListItemMetrics {
            inner_padding: Padding::hv(6.0, 2.0), outer_padding: Padding::hv(7.0, 1.0),
            selection_background_corner_size: CornerSize::Dp(4.0), icon_text_gap: 3.0,
        }
    }
}

impl SimpleListItemStyle {
    /// `SimpleListItemStyle.light()`: gray 11 selected, blue 11 selected in a focused list.
    pub fn light(p: &Palette) -> SimpleListItemStyle {
        SimpleListItemStyle { colors: SimpleListItemColors::new(p.gray(11), p.blue(11)), metrics: SimpleListItemMetrics::default_metrics() }
    }
    /// `SimpleListItemStyle.dark()`: gray 2 selected, blue 2 selected in a focused list.
    pub fn dark(p: &Palette) -> SimpleListItemStyle {
        SimpleListItemStyle { colors: SimpleListItemColors::new(p.gray(2), p.blue(2)), metrics: SimpleListItemMetrics::default_metrics() }
    }
}

impl LazyTreeStyle {
    /// `LazyTreeStyle.light()`: gray 11 selected, blue 11 selected in a focused tree.
    pub fn light(p: &Palette) -> LazyTreeStyle { LazyTreeStyle::new(p.gray(11), p.blue(11)) }
    /// `LazyTreeStyle.dark()`: gray 4 selected, not the list's gray 2, and blue 2 in a focused tree.
    pub fn dark(p: &Palette) -> LazyTreeStyle { LazyTreeStyle::new(p.gray(4), p.blue(2)) }
    fn new(selected: Color, selected_active: Color) -> LazyTreeStyle {
        let chevron_collapsed = IconKey::new("general/chevron-right.svg", "expui/general/chevronRight.svg");
        let chevron_expanded = IconKey::new("general/chevron-down.svg", "expui/general/chevronDown.svg");
        LazyTreeStyle {
            colors: SimpleListItemColors::new(selected, selected_active),
            // `LazyTreeMetrics.defaults()`: 7 + 16 points of indent.
            metrics: LazyTreeMetrics {
                indent_size: 23.0, chevron_content_gap: 2.0, element_min_height: 24.0,
                simple_list_item_metrics: SimpleListItemMetrics {
                    inner_padding: Padding::all(4.0), outer_padding: Padding::hv(12.0, 0.0),
                    selection_background_corner_size: CornerSize::Dp(2.0), icon_text_gap: 4.0,
                },
            },
            icons: LazyTreeIcons {
                chevron_collapsed: chevron_collapsed.clone(), chevron_expanded: chevron_expanded.clone(),
                chevron_selected_collapsed: chevron_collapsed, chevron_selected_expanded: chevron_expanded,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ruwel::Theme;

    #[test]
    fn only_a_selected_row_has_a_background_and_a_focused_list_turns_it_blue() {
        let t = Theme::light();
        let c = &t.simple_list_item.colors;
        assert_eq!((c.background_for(false, false), c.background_for(false, true)), (None, None));
        assert_eq!(c.background_for(true, false), Some(t.palette.gray(11)));
        assert_eq!(c.background_for(true, true), Some(t.palette.blue(11)));
        assert_eq!(c.content_for(true, true), None, "the content keeps the colour around the row");
        let d = Theme::dark();
        assert_eq!(d.simple_list_item.colors.background_for(true, true), Some(d.palette.blue(2)));
    }

    /// The tree's unfocused selection is gray 4 in the dark theme, where the list's is gray 2.
    #[test]
    fn a_dark_tree_selects_in_gray_4() {
        let d = Theme::dark();
        assert_eq!(d.lazy_tree.colors.background_for(true, false), Some(d.palette.gray(4)));
        assert_eq!(d.simple_list_item.colors.background_for(true, false), Some(d.palette.gray(2)));
        assert_eq!(d.lazy_tree.colors.background_for(true, true), Some(d.palette.blue(2)));
    }
}
