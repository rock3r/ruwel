//! Clippy rejects direct calls to Rune's memo, through every path, with Ruwel's clippy.toml
//! (docs/memo.md). Runs `cargo clippy` on the small crate in tests/clippy_ban/, which calls
//! `rune::memo::memo`, its re-export `rune::memo`, and `rune::memo::cached`, and once more with
//! `#[allow(clippy::disallowed_methods)]` as `ruwel::memo_pure` does.
//!
//! The crate builds in a target directory of its own: the one `cargo test` uses is locked while
//! the tests run. The first run checks Rune there once; later runs reuse it.
use std::path::Path;
use std::process::Command;

#[test]
fn clippy_rejects_direct_calls_to_runes_memo() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("clippy_ban");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let fixture = std::fs::read_to_string(here.join("tests/clippy_ban/fixture.rs")).unwrap();
    std::fs::write(dir.join("src/lib.rs"), &fixture).unwrap();
    let rune = here.join("../vendor/rune/crates/rune").canonicalize().expect("vendor/rune: run ./setup.sh");
    // The crate is outside the repository, where .cargo/config.toml does not reach: it names the
    // crates that file patches itself (the patched winit, setup.sh and docs/POPUP_HOSTS.md section 5,
    // and the crates Rune vendors), each at its absolute path.
    let config = std::fs::read_to_string(here.join("../.cargo/config.toml")).unwrap();
    let patches: String = config.lines()
        .skip_while(|l| l.trim() != "[patch.crates-io]")
        .filter_map(|l| {
            let (name, rest) = l.split_once(" = { path = \"")?;
            let path = here.join("..").join(rest.strip_suffix("\" }")?);
            let path = path.canonicalize().unwrap_or_else(|_| panic!("{}: run ./setup.sh", path.display()));
            Some(format!("{name} = {{ path = {:?} }}\n", path.display().to_string()))
        })
        .collect();
    assert!(patches.contains("winit = "), "no winit patch in .cargo/config.toml");
    std::fs::write(dir.join("Cargo.toml"), format!(
        "[package]\nname = \"clippy-ban-fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n\
         [workspace]\n\n[dependencies]\nrune = {{ path = {:?} }}\n\n[patch.crates-io]\n{patches}",
        rune.display().to_string())).unwrap();
    // The same versions as Ruwel, so no download and no other build of Rune's dependencies.
    std::fs::copy(here.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["clippy", "--offline", "--quiet", "--message-format=short", "--target-dir"])
        .arg(dir.join("target"))
        .args(["--", "-D", "clippy::disallowed_methods"])
        .current_dir(&dir)
        .env("CLIPPY_CONF_DIR", here)
        .output()
        .expect("run cargo clippy");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "Clippy accepted the fixture:\n{stderr}");
    let flagged: Vec<usize> = stderr.lines().filter_map(flagged_line).collect();
    for (n, line) in fixture.lines().enumerate() {
        let n = n + 1;
        if let Some(what) = line.split("// REJECT ").nth(1) {
            assert!(flagged.contains(&n), "Clippy accepted the {what} call on line {n}:\n{stderr}");
        }
        if let Some(what) = line.split("// ACCEPT ").nth(1) {
            assert!(!flagged.contains(&n), "Clippy rejected the {what} call on line {n}:\n{stderr}");
        }
    }
}

/// The line of `src/lib.rs` that a short Clippy message flags as disallowed. Windows writes the
/// path with `\`.
fn flagged_line(message: &str) -> Option<usize> {
    if !message.contains("disallowed") { return None; }
    message.replace('\\', "/").strip_prefix("src/lib.rs:")?.split(':').next()?.parse().ok()
}

#[test]
fn a_flagged_line_reads_with_either_path_separator() {
    let message = "lib.rs:7:5: error: use of a disallowed method `rune::memo::memo`";
    assert_eq!(flagged_line(&format!("src/{message}")), Some(7));
    assert_eq!(flagged_line(&format!("src\\{message}")), Some(7));
    assert_eq!(flagged_line("src/lib.rs:7:5: warning: unused variable"), None);
}
