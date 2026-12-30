//! Ruwel showcase, native window. `cargo run --bin showcase`;
//! `-- --snap out.png --scene checkboxes-dark --scale 2` renders one section headless.
fn main() {
    // On Windows, the installer is this program with the package behind it, and the installed program
    // also uninstalls itself. Both end here. See ../../../../docs/packaging.md.
    #[cfg(windows)]
    rune_update::win_install::cli::run_if_asked_with_product(
        // Without a scheme, the installer would register `ruwel-showcase:` links.
        || Some(rune_update::win_install::ProductSpec::new("Ruwel Showcase", "dev.ruwel.showcase", "showcase.exe", env!("CARGO_PKG_VERSION")).with_scheme("")),
        || None,
    );
    ruwel_showcase::run();
}
