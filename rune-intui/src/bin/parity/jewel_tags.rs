//! The Jewel test tags that Ruwel's derived keys stand for (#494). Jewel tags every combo box popup
//! `Jewel.ComboBox.Popup`, every combo box list `Jewel.ComboBox.List` and every speed search input
//! `SpeedSearchArea.Input`, and a Compose test tag may repeat. Ruwel keys those elements from the
//! component's own key (`ruwel::derived_keys`), since a Rune key must be unique in a frame. The
//! harness matches Rune's nodes to Jewel's by key, so it reads each derived key as Jewel's tag; only
//! the harness knows the tags.
use ruwel::derived_keys::{CONTAINER, LIST, SEARCH_INPUT, has_suffix};

/// Each derived key's suffix, and the Jewel tag a key with it stands for.
const TAGS: [(&str, &str); 3] = [
    (CONTAINER, "Jewel.ComboBox.Popup"),
    (LIST, "Jewel.ComboBox.List"),
    (SEARCH_INPUT, "SpeedSearchArea.Input"),
];

/// The Jewel test tag that `key` stands for, or `None` for a key that isn't derived.
pub fn jewel_tag(key: &str) -> Option<&'static str> {
    TAGS.iter().find(|(suffix, _)| has_suffix(key, suffix)).map(|(_, tag)| *tag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruwel::derived_keys::{combo_box_list, combo_box_popup_container, speed_search_input};

    /// Each derived key reads as its Jewel tag, and no other key does.
    #[test]
    fn derived_keys_read_as_jewels_tags() {
        assert_eq!(jewel_tag(&combo_box_popup_container("cb_popup")), Some("Jewel.ComboBox.Popup"));
        assert_eq!(jewel_tag(&combo_box_list("lcb_popup")), Some("Jewel.ComboBox.List"));
        assert_eq!(jewel_tag(&speed_search_input("ss_files")), Some("SpeedSearchArea.Input"));
        for other in ["cb_popup", "lcb_popup_3", "ss_files_input", ".list", "list", "a.listing"] {
            assert_eq!(jewel_tag(other), None, "{other}");
        }
    }
}
