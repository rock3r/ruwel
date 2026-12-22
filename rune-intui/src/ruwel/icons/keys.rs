//! Typed icon keys, as Jewel's `IconKey` (`org.jetbrains.jewel.ui.icon`). A key names an icon by its
//! path in the old and the new UI; Ruwel draws the new UI, so it reads the new-UI path.
//! [`AllIconsKeys`] holds every IntelliJ Platform icon Jewel has a key for, with Jewel's names: it is
//! generated at build time from the `AllIconsKeys.java` in the `jewel-ui` sources JAR that setup.sh
//! fetches, at the version the oracle uses.
//!
//! Jewel's keys also carry a class (`iconClass`) whose class loader reads the file. Ruwel has no
//! class loaders: [`Icons`](super::Icons) tries its sources in order (see `Icons::with_app_sources`).

/// An icon key: the icon's path in the old UI and in the new UI. `IconKey::intellij` is Jewel's
/// `IntelliJIconKey`; `IconKey::path` is `PathIconKey`, one path for both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IconKey { old_ui: &'static str, new_ui: &'static str }

impl IconKey {
    /// `IntelliJIconKey(oldUiPath, newUiPath)`.
    pub const fn intellij(old_ui: &'static str, new_ui: &'static str) -> IconKey { IconKey { old_ui, new_ui } }
    /// `PathIconKey(path)`: the same path in both UIs, such as an app's own icon.
    pub const fn path(path: &'static str) -> IconKey { IconKey { old_ui: path, new_ui: path } }
    /// `IconKey.path(isNewUi)`.
    pub const fn path_for(&self, new_ui: bool) -> &'static str { if new_ui { self.new_ui } else { self.old_ui } }
    /// The path Ruwel reads: the new-UI path.
    pub const fn new_ui_path(&self) -> &'static str { self.new_ui }
    /// The path the old UI reads.
    pub const fn old_ui_path(&self) -> &'static str { self.old_ui }
}

/// Every IntelliJ Platform icon key in Jewel at the pinned version, with Jewel's names:
/// `AllIconsKeys.General.Settings` is `AllIconsKeys::General::Settings`. [`AllIconsKeys::ALL`] lists
/// them all.
#[allow(non_snake_case)]
pub mod AllIconsKeys { include!(concat!(env!("OUT_DIR"), "/keys_gen.rs")); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(deprecated)]
    fn keys_have_jewels_names_and_paths() {
        assert_eq!(AllIconsKeys::General::Settings, IconKey::intellij("general/settings.svg", "expui/general/settings.svg"));
        assert_eq!(AllIconsKeys::Actions::AddList.path_for(false), "actions/addList.svg");
        assert_eq!(AllIconsKeys::Actions::AddList.path_for(true), "expui/bookmarks/addBookmarksList.svg");
        // A key of a nested class, and the one key outside any class.
        assert_eq!(AllIconsKeys::Debugger::ThreadStates::Idle.new_ui_path(), "expui/status/success.svg");
        assert_eq!(AllIconsKeys::Icon.new_ui_path(), "icon.png");
        assert_eq!(IconKey::path("app/logo.svg").path_for(false), "app/logo.svg");
    }

    #[test]
    fn all_lists_every_key_of_jewel_once() {
        // 1412 keys in AllIconsKeys.java at Jewel 0.45.0: 0.43.0 had 1411, and 0.45 adds
        // General.CodeBrackets.
        assert_eq!(AllIconsKeys::ALL.len(), 1412);
        let mut names: Vec<&str> = AllIconsKeys::ALL.iter().map(|(n, _)| *n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 1412);
        assert!(AllIconsKeys::ALL.contains(&("General.Settings", AllIconsKeys::General::Settings)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn every_new_ui_path_is_in_the_pinned_icons_jar_but_the_product_icon_and_newer_ones() {
        use super::super::{IconSource, JAR_PATH, Jar};
        let jar = Jar::open(JAR_PATH).expect("run ./setup.sh first");
        let missing: Vec<&str> = AllIconsKeys::ALL.iter().filter(|(_, k)| jar.bytes(k.new_ui_path()).is_none()).map(|(n, _)| *n).collect();
        // The product icon, which Jewel deprecates: IntelliJ ships it with each product, not in the
        // icons JAR. And the keys whose New UI icons came after the pinned 263.7307.200 icons JAR,
        // which is also the JAR that Jewel 0.45 builds its own samples with: General.Home, new in
        // Jewel 0.43, and the two corner moves and the code brackets, new in 0.45.
        assert_eq!(missing, ["Actions.MoveToTopLeft", "Actions.MoveToTopRight", "General.CodeBrackets", "General.Home", "Icon"]);
    }
}
