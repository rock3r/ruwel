//! Icon sources an app adds next to the platform's: a folder on disk and a bundle of files built
//! into the app. Both are read as the platform's icons are, so an app icon gets its `_dark`, `@2x`,
//! size and stroke variants from the same folder or bundle, by the same file names.
use super::IconSource;
use std::sync::Arc;

/// Icons in a folder on disk, by their path inside it (native only). A path that is absolute or
/// leaves the folder (`..`) reads nothing.
#[cfg(not(target_arch = "wasm32"))]
pub struct Folder(std::path::PathBuf);

#[cfg(not(target_arch = "wasm32"))]
impl Folder {
    pub fn new(root: impl Into<std::path::PathBuf>) -> Folder { Folder(root.into()) }
}

#[cfg(not(target_arch = "wasm32"))]
impl IconSource for Folder {
    fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        use std::path::{Component, Path};
        let rel = Path::new(path);
        if !rel.components().all(|c| matches!(c, Component::Normal(_))) { return None }
        std::fs::read(self.0.join(rel)).ok().map(Arc::from)
    }
}

/// Icons built into the app, such as files added with `include_bytes!`, by path. Works on web.
pub struct Bundle(&'static [(&'static str, &'static [u8])]);

impl Bundle {
    pub const fn new(files: &'static [(&'static str, &'static [u8])]) -> Bundle { Bundle(files) }
}

impl IconSource for Bundle {
    fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.iter().find(|(p, _)| *p == path).map(|(_, b)| Arc::from(*b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_folder_reads_files_under_its_root_and_nothing_outside_it() {
        let dir = std::env::temp_dir().join(format!("ruwel-folder-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/logo.svg"), b"<svg/>").unwrap();
        std::fs::write(dir.join("outside.svg"), b"<svg/>").unwrap();
        let folder = Folder::new(dir.join("app"));
        assert_eq!(folder.bytes("logo.svg").as_deref(), Some(&b"<svg/>"[..]));
        assert!(folder.bytes("missing.svg").is_none());
        assert!(folder.bytes("../outside.svg").is_none());
        assert!(folder.bytes(dir.join("outside.svg").to_str().unwrap()).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_bundle_reads_its_files_by_path() {
        static FILES: &[(&str, &[u8])] = &[("app/logo.svg", b"<svg/>")];
        let bundle = Bundle::new(FILES);
        assert_eq!(bundle.bytes("app/logo.svg").as_deref(), Some(&b"<svg/>"[..]));
        assert!(bundle.bytes("app/other.svg").is_none());
    }
}
