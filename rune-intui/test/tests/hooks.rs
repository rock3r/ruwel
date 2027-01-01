//! A plain build of this repository builds what ships: without the hooks of Rune's own tests, which change what Rune builds (#1088).
use std::process::Command;

/// What Cargo turns on in a crate of Rune for a build of the whole repository.
fn features(package: &str, edges: &str) -> String {
    let out = Command::new(env!("CARGO")).args(["tree", "--offline", "--workspace", "--invert", package, "--depth", "1", "--edges", edges])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn only_a_build_of_the_tests_has_the_hooks_of_runes_tests() {
    let hook = r#"rune-shell feature "test-hooks""#;
    assert!(features("rune-shell", "normal,build,dev,features").contains(hook), "this looks at the right name");
    assert!(!features("rune-shell", "normal,build,features").contains(hook), "{}", features("rune-shell", "normal,build,features"));
}

/// With the hooks in only one of the two, `cargo test --release` of an app doesn't compile.
#[test]
fn runes_developer_tools_have_the_hooks_too() {
    for package in ["rune-host", "rune-devtools"] {
        let features = features(package, "normal,build,dev,features");
        assert!(features.contains(&format!(r#"{package} feature "test-hooks""#)), "{package}: {features}");
    }
}
