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

/// The pixel at the centre of a cell: inside the checkbox and radio icons' box.
fn centre(px: &[[u8; 4]], scale: u32) -> [u8; 3] { let p = px[(12 * scale * 24 * scale + 12 * scale) as usize]; [p[0], p[1], p[2]] }

#[test]
fn themed_checkboxes_get_the_light_palette_and_dark_keeps_the_files_colours() {
    // #28: rows 4 (light) and 5 (dark), cells in the order of the fixture's THEMED. Both themes read
    // the themes/expUI/icons/dark/ files; only Int UI light declares a palette for them.
    for scale in [1, 2] {
        let img = snap("normal", scale);
        // checkBox: Checkbox.Background.Default is Gray14 in light; the file's own fill is #2B2D30.
        assert_eq!(centre(&cell(&img, 4, 0, scale), scale), [0xFF, 0xFF, 0xFF], "light checkBox at {scale}x");
        assert_eq!(centre(&cell(&img, 5, 0, scale), scale), [0x2B, 0x2D, 0x30], "dark checkBox at {scale}x");
        // checkBoxDisabled: Checkbox.Background.Disabled is Gray13 (#F7F8FA) in light.
        assert_eq!(centre(&cell(&img, 4, 3, scale), scale), [0xF7, 0xF8, 0xFA], "light checkBoxDisabled at {scale}x");
        assert_ne!(centre(&cell(&img, 5, 3, scale), scale), [0xF7, 0xF8, 0xFA], "dark checkBoxDisabled at {scale}x");
    }
}

#[test]
fn a_theme_switch_patches_a_cached_icon_again() {
    // The same request under Int UI light, a palette with a red box, and Int UI light again,
    // through one cache: the second must be red, and the third must match the first.
    for scale in [1, 2] {
        let img = snap("theme-switch", scale);
        let (first, red, again) = (cell(&img, 0, 0, scale), cell(&img, 0, 1, scale), cell(&img, 0, 2, scale));
        assert_eq!(centre(&first, scale), [0xFF, 0xFF, 0xFF], "{scale}x: Int UI light's box is not Gray14");
        assert_eq!(centre(&red, scale), [0xDB, 0x3B, 0x4B], "{scale}x: the switched theme's box is not Red4");
        assert!(first == again, "{scale}x: switching back does not draw the first icon again");
    }
}

/// Renders the `normal` scene at a fractional `scale` ("1.25", "1.5").
fn snap_at(scale: &str) -> Img {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("icons_layout_{scale}_{}_{n}.png", std::process::id()));
    let status = Command::new(BIN).args(["--fixture", "icons", "--scene", "normal", "--scale", scale, "--snap"]).arg(&out)
        .status().expect("run the fixture");
    assert!(status.success(), "snap at {scale}x failed");
    let img = load(&out);
    let _ = std::fs::remove_file(&out);
    img
}

#[test]
fn layout_modifiers_place_the_icon_where_the_platform_does_at_fractional_scales() {
    // #67. The layout row's cells start at (12 + 40 i, 300) pt. For each display scale, the image
    // box of each cell in device pixels (x, y, width, height), worked out by hand from the
    // platform's rules (`LayerLayout`, `IconUnit.asPixels`, Kotlin's round-half-up):
    // - margin 2, 1, 3 dp and 4 px: the image starts at the rounded left and top margins;
    // - factor 1.25: the 16 pt image's rounded pixel size times 1.25;
    // - fit area 24 x 20 pt: the image grows by min(area / image), 1.25;
    // - fill area 24 x 20 pt: the image grows by max(area / image), 1.5, and is cut at the area;
    // - a 2 dp margin under an icon scale of 1.5: margins and image measured at context scale 1.5.
    let cases: [(&str, f32, [[u32; 4]; 5]); 2] = [
        ("1.25", 1.25, [[3, 1, 20, 20], [0, 0, 25, 25], [0, 0, 25, 25], [0, 0, 30, 25], [4, 4, 30, 30]]),
        ("1.5", 1.5, [[3, 2, 24, 24], [0, 0, 30, 30], [0, 0, 30, 30], [0, 0, 36, 30], [5, 5, 36, 36]]),
    ];
    for (arg, scale, boxes) in cases {
        let img = snap_at(arg);
        let at = |x: u32, y: u32| { let i = ((y * img.w + x) * 4) as usize; [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]] };
        for (i, b) in boxes.iter().enumerate() {
            let (x0, y0) = (((12 + 40 * i) as f32 * scale) as u32, (300.0 * scale) as u32);
            let bg = at(x0 + (31.0 * scale) as u32, y0 + (31.0 * scale) as u32);
            let ink = |p: [u8; 3]| p.iter().zip(bg).any(|(a, b)| a.abs_diff(b) > 40);
            let (mut lo, mut hi) = ([u32::MAX; 2], [0u32; 2]);
            for y in y0..y0 + (32.0 * scale) as u32 { for x in x0..x0 + (32.0 * scale) as u32 {
                if ink(at(x, y)) { lo = [lo[0].min(x - x0), lo[1].min(y - y0)]; hi = [hi[0].max(x - x0 + 1), hi[1].max(y - y0 + 1)]; }
            }}
            assert!(lo[0] >= b[0] && lo[1] >= b[1] && hi[0] <= b[0] + b[2] && hi[1] <= b[1] + b[3],
                "cell {i} at {arg}x: ink {lo:?}..{hi:?} leaves the box {b:?}");
            // settings.svg fills most of its 16 pt box (its viewBox leaves about 1.5 pt clear on each side):
            // the ink spans at least 75% of the image box.
            assert!((hi[0] - lo[0]) as f32 >= 0.75 * b[2] as f32 && (hi[1] - lo[1]) as f32 >= 0.75 * b[3] as f32,
                "cell {i} at {arg}x: ink {lo:?}..{hi:?} is smaller than the box {b:?}");
        }
    }
}

#[test]
fn alpha_and_every_blend_mode_paint_the_colours_jewel_paints() {
    // #68. The paint rows start at (12, 356) pt (light) and (12, 404) pt (dark), one 24 pt cell
    // every 32 pt: alpha 0.5, then a #DB3B4B tint in SrcIn, Hue, Saturation, Luminosity, Color and
    // Multiply. The expected values are Jewel's own pixels (its headless render at 2x), at two
    // solid points of class.svg: the pale fill at the centre and the blue stroke at (28, 16) px.
    let expected: [[[u8; 3]; 2]; 14] = [
        [[239, 244, 252], [150, 182, 245]], [[219, 59, 75], [219, 59, 75]], [[253, 231, 233], [240, 53, 71]],
        [[230, 239, 255], [61, 115, 221]], [[102, 110, 124], [51, 114, 238]], [[255, 231, 233], [221, 61, 77]],
        [[198, 55, 74], [46, 27, 71]],
        [[40, 47, 63], [63, 91, 148]], [[219, 59, 75], [219, 59, 75]], [[77, 37, 41], [246, 83, 99]],
        [[1, 53, 161], [85, 138, 245]], [[97, 110, 137], [59, 113, 222]], [[158, 0, 16], [244, 84, 100]],
        [[32, 12, 23], [72, 32, 73]],
    ];
    let img = snap("normal", 2);
    let at = |x: u32, y: u32| { let i = ((y * img.w + x) * 4) as usize; [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]] };
    for (i, want) in expected.iter().enumerate() {
        let (row, cell) = (i / 7, i % 7);
        let (x0, y0) = ((12 + 32 * cell as u32) * 2, (356 + 48 * row as u32) * 2);
        for (k, (dx, dy)) in [(16, 16), (28, 16)].into_iter().enumerate() {
            let got = at(x0 + dx, y0 + dy);
            assert!(got.iter().zip(want[k]).all(|(a, b)| a.abs_diff(b) <= 1),
                "row {row} cell {cell} at ({dx}, {dy}): {got:?}, Jewel draws {:?}", want[k]);
        }
    }
}

#[test]
fn layered_icons_place_each_layer_where_the_platform_does() {
    // #73. The layered row's cells start at (12 + 40 i, 452) pt. In each cell the half-size
    // class.svg is the only blue ink; the expected box of that image (x, y, width, height, in
    // device pixels) is worked out by hand from the platform's rules (`DefaultIconRenderer`,
    // `LayoutIconLayerRenderer`, `NestedIconLayerRenderer`, `LayerLayout.placement`):
    // - stack: bottom-right in the 16 pt slot of the whole icon;
    // - row: after settings.svg and a 1 pt spacer, at the bottom of the row-high slot;
    // - column: centred in the column-wide slot, above settings.svg;
    // - box: top-right in the box, inside its 2 pt margins;
    // - nested: an icon at a 2 pt margin, scaled 1.5 with its slot.
    // fit_center has no class.svg: there the box is settings.svg's, fitted into a 24 x 16 pt area. The
    // icon takes the size of the image, so the centre align has no room to move it.
    let cases: [(&str, f32, [[u32; 4]; 6]); 3] = [
        ("1", 1.0, [[8, 8, 8, 8], [0, 0, 16, 16], [17, 8, 8, 8], [4, 0, 8, 8], [10, 2, 8, 8], [14, 14, 12, 12]]),
        ("2", 2.0, [[16, 16, 16, 16], [0, 0, 32, 32], [34, 16, 16, 16], [8, 0, 16, 16], [20, 4, 16, 16], [28, 28, 24, 24]]),
        ("1.25", 1.25, [[10, 10, 10, 10], [0, 0, 20, 20], [21, 10, 10, 10], [5, 0, 10, 10], [13, 3, 10, 10], [18, 18, 15, 15]]),
    ];
    for (arg, scale, boxes) in cases {
        let img = snap_at(arg);
        let at = |x: u32, y: u32| { let i = ((y * img.w + x) * 4) as usize; [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]] };
        for (i, b) in boxes.iter().enumerate() {
            let (x0, y0) = (((12 + 40 * i) as f32 * scale) as u32, (452.0 * scale) as u32);
            let bg = at(x0 + (31.0 * scale) as u32, y0 + (31.0 * scale) as u32);
            let ink = |p: [u8; 3]| if i == 1 { p.iter().zip(bg).any(|(a, b)| a.abs_diff(b) > 40) } else { p[2] as i32 - p[0] as i32 > 60 };
            let (mut lo, mut hi) = ([u32::MAX; 2], [0u32; 2]);
            for y in y0..y0 + (32.0 * scale) as u32 { for x in x0..x0 + (32.0 * scale) as u32 {
                if ink(at(x, y)) { lo = [lo[0].min(x - x0), lo[1].min(y - y0)]; hi = [hi[0].max(x - x0 + 1), hi[1].max(y - y0 + 1)]; }
            }}
            assert!(lo[0] >= b[0] && lo[1] >= b[1] && hi[0] <= b[0] + b[2] && hi[1] <= b[1] + b[3],
                "cell {i} at {arg}x: ink {lo:?}..{hi:?} leaves the box {b:?}");
            assert!((hi[0] - lo[0]) as f32 >= 0.6 * b[2] as f32 && (hi[1] - lo[1]) as f32 >= 0.6 * b[3] as f32,
                "cell {i} at {arg}x: ink {lo:?}..{hi:?} is smaller than the box {b:?}");
        }
    }
}

#[test]
fn badges_clear_their_cutout_down_to_the_panel_in_both_themes() {
    // #74. The shape rows' cells start at (12 + 40 i, 564) pt in the light row and 620 pt in the
    // dark one. Worked out by hand from `ShapeIconLayerRenderer` and `LayerLayout.placement`, in
    // device pixels from the cell's corner, over the 16 pt settings.svg:
    // - badge (cell 2): the default badge, a 2.8 pt circle at the top right, clearing a 1.2 pt
    //   margin rounded to whole pixels: (centre, radius, cleared radius);
    // - badge_rect (cell 3): a 6 x 4 pt rectangle at the bottom left, clearing 1 pt around it:
    //   (rectangle, cleared rectangle), each (x, y, width, height).
    type Case = (&'static str, f32, ([f32; 2], f32, f32), ([i32; 4], [i32; 4]));
    let cases: [Case; 3] = [
        ("1", 1.0, ([13.0, 3.0], 2.8, 3.8), ([0, 12, 6, 4], [-1, 11, 8, 6])),
        ("2", 2.0, ([27.0, 6.0], 5.6, 7.6), ([0, 24, 12, 8], [-2, 22, 16, 12])),
        ("1.25", 1.25, ([17.0, 4.0], 3.5, 5.5), ([0, 15, 8, 5], [-1, 14, 11, 8])),
    ];
    for (arg, scale, (centre, r, clear), (rect, cleared)) in cases {
        let img = snap_at(arg);
        let at = |x: i32, y: i32| { let i = ((y as u32 * img.w + x as u32) * 4) as usize; [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]] };
        for row in [564.0, 620.0] {
            let origin = |i: usize| (((12 + 40 * i) as f32 * scale) as i32, (row * scale) as i32);
            let (bx, by) = origin(2);
            let bg = at(bx + (31.0 * scale) as i32, by + (31.0 * scale) as i32);
            let panel = |p: [u8; 3]| p.iter().zip(bg).all(|(a, b)| a.abs_diff(b) <= 4);
            let icon = (16.0 * scale).round() as i32;

            // The badge is red, and every pixel wholly between it and its cleared circle shows the panel.
            let red = at(bx + centre[0] as i32, by + centre[1] as i32);
            assert!(red[0] as i32 - red[2] as i32 > 60, "{arg}x row {row}: the badge's centre is {red:?}, not red");
            let mut ring = 0;
            for y in 0..icon { for x in 0..icon {
                let d = ((x as f32 + 0.5 - centre[0]).powi(2) + (y as f32 + 0.5 - centre[1]).powi(2)).sqrt();
                if d >= r + 0.71 && d <= clear - 0.71 {
                    ring += 1;
                    assert!(panel(at(bx + x, by + y)), "{arg}x row {row}: ({x}, {y}) in the badge's cutout is {:?}, not the panel {bg:?}", at(bx + x, by + y));
                }
            }}
            assert!(scale < 1.5 || ring > 0, "{arg}x: no pixel lies wholly in the cutout ring");

            // The rectangle is blue; the cleared rectangle around it, inside the icon, shows the panel.
            let (rx, ry) = origin(3);
            let [x0, y0, w, h] = rect;
            let blue = at(rx + x0 + w / 2, ry + y0 + h / 2);
            assert!(blue[2] as i32 - blue[0] as i32 > 60, "{arg}x row {row}: the rectangle badge is {blue:?}, not blue");
            let [cx, cy, cw, ch] = cleared;
            let mut margin = 0;
            for y in cy.max(0)..(cy + ch).min(icon) { for x in cx.max(0)..(cx + cw).min(icon) {
                if x >= x0 && x < x0 + w && y >= y0 && y < y0 + h { continue }
                margin += 1;
                assert!(panel(at(rx + x, ry + y)), "{arg}x row {row}: ({x}, {y}) in the rectangle's cutout is {:?}, not the panel {bg:?}", at(rx + x, ry + y));
            }}
            assert!(margin > 0);
        }
    }
}

#[test]
fn stroked_icons_are_outlines_in_the_stroke_colour_in_both_themes() {
    // #29. The stroke rows' cells start at (12 + 40 i, 676) pt in the light row and 732 pt in the
    // dark one. Both rows read light artwork, so the colours are the same in both:
    // - run (cell 0): run_stroke.svg, its white made blue; run.svg itself is green, with no blue;
    // - settings (cell 1): settings.svg's grey made red;
    // - class (cell 2): its light fill made transparent and its blue made green, so the ring's
    //   inside, left of the glyph at (3.4, 8) pt, shows the panel.
    let blue = |p: [u8; 3]| p[2] as i32 - p[0] as i32 > 60 && p[2] as i32 - p[1] as i32 > 30;
    let red = |p: [u8; 3]| p[0] as i32 - p[2] as i32 > 60 && p[0] as i32 - p[1] as i32 > 60;
    let green = |p: [u8; 3]| p[1] as i32 - p[0] as i32 > 40 && p[1] as i32 - p[2] as i32 > 30;
    for (arg, scale) in [("1", 1.0f32), ("2", 2.0)] {
        let img = snap_at(arg);
        let at = |x: u32, y: u32| { let i = ((y * img.w + x) * 4) as usize; [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2]] };
        for row in [676.0, 732.0] {
            let origin = |i: usize| (((12 + 40 * i) as f32 * scale) as u32, (row * scale) as u32);
            let cell = |i: usize| { let (x0, y0) = origin(i); let n = (16.0 * scale) as u32;
                (0..n).flat_map(move |y| (0..n).map(move |x| (x0 + x, y0 + y))).map(|(x, y)| at(x, y)).collect::<Vec<_>>() };
            let count = |i: usize, f: &dyn Fn([u8; 3]) -> bool| cell(i).into_iter().filter(|p| f(*p)).count();
            assert!(count(0, &blue) > 10 && count(0, &green) == 0, "{arg}x row {row}: run is not a blue outline");
            assert!(count(1, &red) > 10, "{arg}x row {row}: settings is not red");
            assert!(count(2, &green) > 10 && count(2, &blue) == 0, "{arg}x row {row}: class is not green");
            let (x0, y0) = origin(2);
            let bg = at(x0 + (31.0 * scale) as u32, y0 + (31.0 * scale) as u32);
            let inside = at(x0 + (3.4 * scale) as u32, y0 + (8.0 * scale) as u32);
            assert!(inside.iter().zip(bg).all(|(a, b)| a.abs_diff(b) <= 4), "{arg}x row {row}: class's fill is {inside:?}, not the panel {bg:?}");
        }
    }
}
