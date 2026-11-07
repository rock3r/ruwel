//! Visual checks for icon resolution (#27). Renders the `icons` fixture headless at 1x and 2x and
//! checks, cell by cell, that what a request draws is pixel for pixel what its expected file
//! draws (the fixture's `reference` scene, written out by hand from IntelliJ's rules). Jewel's
//! standalone renderer does not resolve `@2x` files or size variants, so it cannot be the oracle
//! for these cells; see docs/JEWEL_FINDINGS.md.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_rune-intui");
const CELLS: [&str; 5] = ["settings16", "settings20", "sized20", "add20", "bitmap"];

struct Img { w: u32, rgba: Vec<u8> }

/// Renders `scene` at `scale` into a file of its own: Cargo runs tests in parallel, and two
/// renders must never write the same file while another test reads it.
fn snap(scene: &str, scale: u32) -> Img {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let out = dir.join(format!("icons_{scene}_{scale}x_{}_{n}.png", std::process::id()));
    let status = Command::new(BIN)
        .args(["--fixture", "icons", "--scene", scene, "--scale", &scale.to_string(), "--snap"])
        .arg(&out)
        .status()
        .expect("run the fixture");
    assert!(status.success(), "snap {scene} at {scale}x failed");
    let img = load(&out);
    let _ = std::fs::remove_file(&out);
    img
}

fn load(p: &Path) -> Img {
    let mut reader = png::Decoder::new(std::fs::File::open(p).unwrap()).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "{} is RGBA", p.display());
    buf.truncate(info.buffer_size());
    Img { w: info.width, rgba: buf }
}

/// The 24 pt cell of `cell` in a row (0 light, 1 dark, 2 light patched, 3 dark patched), in device pixels.
fn cell(img: &Img, row: u32, cell: usize, scale: u32) -> Vec<[u8; 4]> {
    let (x0, y0) = ((12 + 32 * cell as u32) * scale, (48 * row + 12) * scale);
    let mut px = Vec::new();
    for y in y0..y0 + 24 * scale {
        for x in x0..x0 + 24 * scale {
            let i = ((y * img.w + x) * 4) as usize;
            px.push([img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]);
        }
    }
    px
}

/// Pixels that differ from the cell's top-left (background) pixel: the icon's ink.
fn ink(px: &[[u8; 4]]) -> usize { px.iter().filter(|p| **p != px[0]).count() }

#[test]
fn every_cell_draws_its_expected_file_at_1x_and_2x() {
    for scale in [1, 2] {
        let (normal, reference) = (snap("normal", scale), snap("reference", scale));
        for row in 0..2 {
            for (i, name) in CELLS.iter().enumerate() {
                let (got, want) = (cell(&normal, row, i, scale), cell(&reference, row, i, scale));
                assert!(ink(&want) > 0, "{name} row {row} {scale}x: the expected file draws nothing");
                assert!(got == want, "{name} row {row} at {scale}x does not draw its expected file");
            }
        }
    }
}

#[test]
fn the_size_variant_and_the_retina_bitmap_change_the_pixels() {
    // Guards against a reference scene that resolves the same file as the request would: these
    // pairs draw different files, so their pixels must differ.
    for scale in [1, 2] {
        let img = snap("normal", scale);
        for row in 0..2 {
            let (scaled, sized) = (cell(&img, row, 1, scale), cell(&img, row, 2, scale));
            assert!(scaled != sized, "row {row} {scale}x: the size variant draws like the scaled icon");
        }
    }
    let (one, two) = (snap("normal", 1), snap("normal", 2));
    for row in 0..2 {
        // The 1x bitmap upscaled to the 2x grid would repeat each pixel 2x2; the @2x file does not.
        let (b1, b2) = (cell(&one, row, 4, 1), cell(&two, row, 4, 2));
        let upscaled: Vec<[u8; 4]> = (0..48 * 48).map(|i| b1[(i / 48 / 2) * 24 + (i % 48) / 2]).collect();
        assert!(upscaled != b2, "row {row}: 2x draws the 1x bitmap, not resumeScaled@2x");
    }
}

/// The patched rows (#30): light is row 2, dark is row 3; cells in the order of the fixture's PATCHED.
const PATCHED: [&str; 5] = ["replace", "unless", "alpha", "remove", "add"];

/// The colour of the cell's most saturated pixel: what a patch painted the icon with.
fn ink_colour(px: &[[u8; 4]]) -> [u8; 3] {
    let p = px.iter().max_by_key(|p| p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap()).unwrap();
    [p[0], p[1], p[2]]
}

#[test]
fn patches_recolour_the_icon_and_a_condition_that_does_not_match_changes_nothing() {
    for scale in [1, 2] {
        let img = snap("normal", scale);
        let (light, dark) = (cell(&img, 0, 0, scale), cell(&img, 1, 0, scale));
        for (i, name) in PATCHED.iter().enumerate() {
            let (pl, pd) = (cell(&img, 2, i, scale), cell(&img, 3, i, scale));
            assert!(pl != light, "{name} at {scale}x: the light patch changes nothing");
            // `replace` matches only the light file's #6C707E, so the dark icon is drawn as it is.
            if *name == "replace" {
                assert!(pd == dark, "replace at {scale}x: the dark row should be untouched");
            } else {
                assert!(pd != dark, "{name} at {scale}x: the dark patch changes nothing");
            }
        }
        // Blue (#3574F0) from replace and remove-then-add, red (#DB3B4B) from unless.
        let blue = |c: [u8; 3]| c[2] > 200 && c[0] < 100;
        let red = |c: [u8; 3]| c[0] > 180 && c[2] < 120;
        assert!(blue(ink_colour(&cell(&img, 2, 0, scale))), "replace is not blue at {scale}x");
        assert!(red(ink_colour(&cell(&img, 2, 1, scale))), "unless is not red at {scale}x");
        assert!(blue(ink_colour(&cell(&img, 2, 3, scale))), "remove then add is not blue at {scale}x");
    }
}

/// Pixels the red stroke dominates: red well above blue.
fn red_ink(px: &[[u8; 4]]) -> usize { px.iter().filter(|p| p[0] as i32 - p[2] as i32 > 60).count() }

#[test]
fn the_showcase_stroke_is_thinner_than_a_one_unit_stroke() {
    // The showcase's Icon patching page adds a half-unit stroke, so it outlines the icon rather
    // than covering it. Cells: the plain icon, the showcase's patcher, the fixture's one-unit stroke.
    for scale in [1, 2] {
        let img = snap("showcase-stroke", scale);
        let (plain, half, one) = (cell(&img, 0, 0, scale), cell(&img, 0, 1, scale), cell(&img, 0, 2, scale));
        assert_eq!(red_ink(&plain), 0, "{scale}x: the plain icon has red ink");
        assert!(red_ink(&half) > 0, "{scale}x: the showcase's patcher draws no stroke");
        assert!(red_ink(&half) < red_ink(&one), "{scale}x: the showcase's stroke ({}) is not thinner than one unit ({})", red_ink(&half), red_ink(&one));
    }
}
