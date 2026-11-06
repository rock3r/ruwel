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

/// The 24 pt cell of `cell` in the light (row 0) or dark (row 1) row, in device pixels.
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
