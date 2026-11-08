//! Patched icons against the IDE's Swing renderer (#56). The oracle's `renderJsvg` task draws the
//! patched `settings.svg` cells through the IntelliJ Platform's SVG loader (JSVG), as the IDE's
//! Swing side does, into `out/jsvg` (or `$RUWEL_JSVG_DIR`). This test draws the same cells with
//! Ruwel's patcher and resvg and compares them. Jewel stays the parity oracle; JSVG is a reference.
//!
//! Without the JSVG files the test says so and passes, because they need the oracle (JDK 25) to
//! run first. With `RUWEL_REQUIRE_JSVG=1`, as the nightly job runs it, missing files fail it.
use resvg::{tiny_skia, usvg};
use ruwel::icons::{IconSource, Jar, JAR_PATH, SvgPatcher};
use std::path::PathBuf;

/// The cells of the oracle's JsvgRender.kt: the icons fixture's five, then `remove_only`.
fn patcher(cell: &str) -> SvgPatcher {
    let p = SvgPatcher::new();
    match cell {
        "replace" => p.replace_if_matches("fill", "#6c707e", "#3574F0"),
        "unless" => p.replace_unless_matches("fill", "none", "#DB3B4B"),
        "alpha" => p.replace_unless_matches("fill", "none", "#3574F080"),
        "remove" => p.remove("fill").add("fill", "#3574F0"),
        "add" => p.add("stroke", "#DB3B4B").add("stroke-width", "1"),
        "remove_only" => p.remove("fill"),
        _ => unreachable!("{cell}"),
    }
}

const CELLS: [&str; 5] = ["replace", "unless", "alpha", "remove", "add"];

/// The largest mean difference allowed at 2x. resvg and JSVG antialias edges differently, which
/// puts every cell within 1.2 of JSVG; the same icon unpatched is at least 10 away from each cell
/// a patch changes. At 1x a 16 px icon is mostly edges, so the test does not judge 1x.
const LIMIT_2X: f64 = 3.0;

/// The directory of the JSVG renders, or None (after saying why) when they are not there.
fn jsvg_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("RUWEL_JSVG_DIR").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../out/jsvg")));
    if dir.join("light_replace_2x.png").exists() { return Some(dir) }
    let how = "run `./gradlew renderJsvg` in jewel-oracle first";
    assert!(std::env::var_os("RUWEL_REQUIRE_JSVG").is_none(), "no JSVG renders in {}: {how}", dir.display());
    eprintln!("skipped: no JSVG renders in {}; {how}", dir.display());
    None
}

/// Straight-alpha RGBA8 of a PNG.
fn load(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    let mut d = png::Decoder::new(std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = d.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// Ruwel's patched `settings.svg` (or its dark file) at `scale`, as straight-alpha RGBA8.
fn ruwel(cell: &str, dark: bool, scale: u32) -> (u32, u32, Vec<u8>) {
    let file = if dark { "expui/general/settings_dark.svg" } else { "expui/general/settings.svg" };
    let bytes = Jar::open(JAR_PATH).expect("run ./setup.sh first").bytes(file).unwrap();
    let svg = patcher(cell).apply(&bytes).expect("the patcher parses settings.svg");
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default()).unwrap();
    let px = 16 * scale;
    let mut pixmap = tiny_skia::Pixmap::new(px, px).unwrap();
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale as f32, scale as f32), &mut pixmap.as_mut());
    (px, px, pixmap.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect())
}

/// The mean difference per channel, on 0 to 255, with colour weighted by coverage so that the
/// colour of a nearly transparent pixel counts for little.
fn mean_delta(a: &[u8], b: &[u8]) -> f64 {
    let sum: f64 = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).map(|(p, q)| {
        let (pa, qa) = (p[3] as f64 / 255.0, q[3] as f64 / 255.0);
        (0..3).map(|i| (p[i] as f64 * pa - q[i] as f64 * qa).abs()).sum::<f64>() + (p[3] as f64 - q[3] as f64).abs()
    }).sum();
    sum / (a.len() as f64)
}

fn alpha_sum(rgba: &[u8]) -> u64 { rgba.as_chunks::<4>().0.iter().map(|p| p[3] as u64).sum() }

#[test]
fn patched_cells_draw_as_the_ides_swing_renderer_draws_them() {
    let Some(dir) = jsvg_dir() else { return };
    let mut report = Vec::new();
    for (theme, dark) in [("light", false), ("dark", true)] {
        for cell in CELLS {
            for scale in [1, 2] {
                let (w, h, jsvg) = load(&dir.join(format!("{theme}_{cell}_{scale}x.png")));
                let (rw, rh, ours) = ruwel(cell, dark, scale);
                assert_eq!((w, h), (rw, rh), "{theme} {cell} {scale}x: size");
                let delta = mean_delta(&ours, &jsvg);
                report.push(format!("{theme} {cell} {scale}x: {delta:.3}"));
                if scale == 2 { assert!(delta < LIMIT_2X, "{theme} {cell} 2x differs from JSVG by {delta:.3}") }
            }
        }
    }
    eprintln!("mean difference from JSVG:\n{}", report.join("\n"));
}

#[test]
fn a_plain_remove_reaches_the_root_in_ruwel_and_jewel_but_not_in_the_ides_swing_renderer() {
    let Some(dir) = jsvg_dir() else { return };
    for (theme, dark) in [("light", false), ("dark", true)] {
        // The IDE's loader leaves the root's `fill="none"`, which the path then inherits: nothing is
        // drawn. Ruwel removes it from the root too, as Jewel does, and the path is drawn in the
        // default black. docs/JEWEL_FINDINGS.md records the difference.
        let (_, _, jsvg) = load(&dir.join(format!("{theme}_remove_only_2x.png")));
        let (_, _, ours) = ruwel("remove_only", dark, 2);
        assert_eq!(alpha_sum(&jsvg), 0, "{theme}: the Swing side draws nothing");
        assert!(alpha_sum(&ours) > 0, "{theme}: Ruwel draws the icon in black");
    }
}
