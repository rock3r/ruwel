mod activation;
pub mod app_view;
pub mod automation;
pub mod badge;
pub mod banner;
pub mod button;
pub mod chain;
pub mod checkbox;
pub mod content;
pub mod ui_key;
pub mod on_off_button;
pub mod divider;
pub mod fonts;
pub mod group_header;
pub mod chip;
pub mod icon_button;
pub mod icons;
pub mod image;
pub mod interaction;
pub mod derived_keys;
pub mod field_keys;
pub mod info_text;
pub mod inspector;
pub mod wrapping;
#[cfg(test)]
mod window_keys_tests;
mod landed_press;
mod window_keys;
pub mod lazy_tree;
pub mod a11y_audit;
pub mod layout_lint;
pub mod view_times;
#[cfg(test)]
mod layout_lint_review;
pub mod link;
pub mod popup;
pub mod release;
pub mod shared_popup;
pub mod dialog;
pub mod in_window_popup;
pub mod menu;
pub mod menu_bar;
pub mod context_menu;
pub mod got_it;
pub mod menu_position;
pub mod split_button;
pub mod combo_box;
pub use combo_box::{ComboBoxProps, combo_box, combo_box_popup};
pub mod list_combo_box;
pub use list_combo_box::{ListComboBoxProps, ListComboState, list_combo_box, list_combo_box_popup};
pub mod progress_bar;
pub mod circular_progress;
mod carry_over;
pub mod code;
#[cfg(test)]
mod progress_motion_tests;
pub use circular_progress::{circular_progress_indicator, circular_progress_indicator_at, circular_progress_indicator_big, circular_progress_indicator_big_at};
pub mod markdown;
pub use markdown::{MarkdownCode, MarkdownContents, MarkdownDocument, MarkdownExtension, MarkdownHighlighting, MarkdownImage, MarkdownImageContent, markdown, markdown_with, markdown_with_images, lazy_markdown, lazy_markdown_with_menu, LazyMarkdownContents, MarkdownPanes, markdown_with_menu, sync_markdown_scrolling};
pub mod memo;
pub mod perf_warn;
pub mod scroll_indicator;
pub mod scrollable_container;
pub mod search;
pub mod search_text_field;
pub mod segmented_control;
pub mod list_selection;
pub mod selectable_list;
pub mod speed_search;
pub mod caret;
pub mod slider;
pub mod split_layout;
pub mod tab_strip;
pub mod text_context_menu;
pub mod text_field;
pub mod title_bar;
pub mod theme;
pub mod animated_section;
pub use animated_section::{ANIMATED_SECTION_MS, AnimatedSectionState, animated_section};
pub mod skeleton;
pub use skeleton::{Loading, LoadingState, SkeletonShape, skeleton, skeleton_like};
pub mod tooltip;
pub use tooltip::{TooltipState, tooltip_area, tooltip_popup, tooltip_text};
pub mod tree;

pub use button::{ButtonKind, button, button_with};
pub use content::{Content, Label};
pub use ui_key::UiKey;
pub use chain::ChainHandlers;
pub use chip::{chip, chip_with, radio_button_chip, radio_button_chip_with, toggleable_chip, toggleable_chip_with};
pub use on_off_button::on_off_button;
pub use checkbox::{ToggleableState, bare_checkbox, bare_radio, bare_tri_state_checkbox, checkbox, checkbox_with, radio, radio_with, tri_state_checkbox, tri_state_checkbox_with};
pub use icon_button::{IconButton, IconButtonKind, icon_action_button, icon_action_tooltip_placement, icon_button, selectable_icon_action_button, selectable_icon_button,
                      toggleable_icon_action_button, toggleable_icon_button};
pub use icons::{BlendMode, Horizontal, IconAlign, IconHints, IconLayer, IconLayout, KeyIcon, Shape as IconShape, IconScale, IconUnit, Icons, SizeVariantPolicy, SvgPatcher, ThemeIconData, Tint, Vertical};
pub use interaction::{ComponentState, FocusLeft, HasIx, Ix, interactive, note_press, track_hover, track_window_activation};
pub use badge::{badge, clickable_badge};
pub use banner::{BannerIcon, BannerKind, BannerLink, BannerMore, default_banner, inline_banner};
pub use divider::{DividerLook, Orientation, divider, divider_with};
pub use group_header::group_header;
pub use info_text::info_text;
pub use inspector::{HasInspector, Inspector, InspectorShortcuts};
pub use link::{external_link, link};
pub use progress_bar::{horizontal_progress_bar, indeterminate_horizontal_progress_bar, indeterminate_horizontal_progress_bar_at, indeterminate_horizontal_progress_bar_filling};
pub use scroll_indicator::{IndicatorOptions, scroll_indicator};
pub use scrollable_container::{HasScrolls, ScrollKeys, Scrolls, TwoWayScrollKeys, bottom_following_container, horizontally_scrollable_container, two_way_scrollable_container, vertically_scrollable_container};
pub use segmented_control::{segmented_control, segmented_control_with};
pub use slider::slider;
pub use split_layout::{Panes, SplitKeys, horizontal_split_layout, vertical_split_layout};
pub use tab_strip::{TabActions, TabItem, TabKind, TabStripKeys, tab_strip};
pub use memo::{memo_pure, view_pass};
pub use search_text_field::{SearchKeys, SearchTextField};
pub use text_field::{Outline, TextField, text_field, text_field_with_menu};
pub use title_bar::{TitleBarScope, title_bar, title_bar_with_style};
pub use theme::Theme;

#[cfg(test)]
mod pixel_centring_tests;
#[cfg(test)]
mod scoped_motion_tests;
#[cfg(test)]
mod shown_state_tests;
#[cfg(test)]
mod window_activation_tests;

/// The accessibility tree as a `serde_json` value. Rune dumps it as its own `rune_json::Value`;
/// Ruwel's lint and tests walk it with `serde_json`, so this reads it through its JSON text.
pub trait AccessibilityValue {
    /// `Runtime::accessibility_json`, as a `serde_json::Value`. A text field has its key here ([`field_keys`]).
    fn accessibility_value(&self) -> serde_json::Value;
}
impl<S: 'static> AccessibilityValue for rune::Runtime<S> {
    fn accessibility_value(&self) -> serde_json::Value { self.core().accessibility_value() }
}
/// Rune's `accessibility_json` of a tree with these elements, as [`AccessibilityValue`] has it.
fn accessibility_value(json: &str, elements: &[rune::ElementInfo]) -> serde_json::Value {
    let mut tree = serde_json::from_str(json).expect("Rune's accessibility tree is valid JSON");
    let parts: Vec<_> = elements.iter().map(|e| field_keys::Part { path: &e.path, key: e.key.as_deref(), role: e.role, rect: e.rect.map(f64::from) }).collect();
    field_keys::give_fields_their_keys(&mut tree, &parts);
    tree
}
/// The tree of a window, or of a popup that Rune's own host shows.
impl AccessibilityValue for rune_host::runtime::RuntimeCore {
    fn accessibility_value(&self) -> serde_json::Value { accessibility_value(&self.accessibility_json().to_string(), &self.elements()) }
}
