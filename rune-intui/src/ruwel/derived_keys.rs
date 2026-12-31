//! The keys Ruwel derives from a component's key for the elements inside it (#494). A Rune key is
//! an element's identity: it carries the element's state, focus, animations and accessibility node,
//! and must be unique in a frame. So an element that every instance of a component has, such as a
//! combo box popup's container, takes a key built from that instance's key, never a constant.

/// The suffix of a combo box popup's container: `<popup_key>.container`.
pub const CONTAINER: &str = ".container";
/// The suffix of a list combo box's list: `<popup_key>.list`.
pub const LIST: &str = ".list";
/// The suffix of a speed search's input: `<list_key>.search_input`.
pub const SEARCH_INPUT: &str = ".search_input";

/// The key of the container of the combo box popup keyed `popup_key`.
pub fn combo_box_popup_container(popup_key: &str) -> String { format!("{popup_key}{CONTAINER}") }

/// The key of the container that scrolls the content of the combo box popup keyed `popup_key`.
pub fn combo_box_popup_viewport(popup_key: &str) -> String { format!("{popup_key}.viewport") }

/// The keys of the content that scrolls there, and of its scrollbar.
pub fn combo_box_popup_scroll(popup_key: &str) -> [String; 2] { [format!("{popup_key}.content"), format!("{popup_key}.scrollbar")] }

/// The key of the list in the list combo box popup keyed `popup_key`.
pub fn combo_box_list(popup_key: &str) -> String { format!("{popup_key}{LIST}") }

/// The key of the input of the speed search over the list or tree keyed `list_key`.
pub fn speed_search_input(list_key: &str) -> String { format!("{list_key}{SEARCH_INPUT}") }

/// The key of the layer that takes the presses of the row, or part of a row, keyed `key`.
pub fn press_layer(key: &str) -> String { format!("{key}.press") }

/// Whether `key` is a component's key with `suffix`, one of the suffixes above.
pub fn has_suffix(key: &str, suffix: &str) -> bool { key.strip_suffix(suffix).is_some_and(|base| !base.is_empty()) }

#[cfg(test)]
mod tests {
    use super::*;

    /// Two components get two different keys for the same inner element (#494).
    #[test]
    fn two_components_get_two_keys() {
        assert_ne!(combo_box_popup_container("a_popup"), combo_box_popup_container("b_popup"));
        assert_ne!(combo_box_list("a_popup"), combo_box_list("b_popup"));
        assert_ne!(speed_search_input("a"), speed_search_input("b"));
    }

    /// A derived key has its suffix after a component's key; the suffix alone, or a key that only
    /// contains it, doesn't.
    #[test]
    fn a_derived_key_has_its_suffix_after_a_key() {
        assert!(has_suffix(&combo_box_list("lcb_popup"), LIST) && has_suffix(&speed_search_input("ss"), SEARCH_INPUT));
        for other in [".list", "list", "a.listing", "lcb_popup_3"] { assert!(!has_suffix(other, LIST), "{other}") }
    }
}
