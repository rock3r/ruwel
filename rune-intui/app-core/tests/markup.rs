//! The marks on a picture, on real pixels.
use ruwel_app_core::markup::{Area, BLOCK, LINE, Mark, Markup, Picture};

const SECRET: [u8; 4] = [12, 200, 34, 255];
const PAPER: [u8; 4] = [250, 250, 250, 255];
const fn area(left: u32, top: u32, right: u32, bottom: u32) -> Area { Area { left, top, right, bottom } }
/// Where the secret is.
const THERE: Area = area(20, 10, 40, 20);

/// A white picture of 100 × 60 with a green secret.
fn original() -> Picture {
    let pixel = |i: u32| if inside(THERE, i % 100, i / 100) { SECRET } else { PAPER };
    Picture::new(100, 60, (0..6000).flat_map(pixel).collect()).unwrap()
}
fn inside(a: Area, x: u32, y: u32) -> bool { (a.left..a.right).contains(&x) && (a.top..a.bottom).contains(&y) }
fn marked(marks: &[Mark]) -> Picture {
    let mut markup = Markup::new(original(), 3.0);
    for mark in marks { assert!(markup.add(*mark), "{mark:?}") }
    markup.picture()
}
fn at(p: &Picture, x: u32, y: u32) -> [u8; 4] { p.rgba()[((y * p.width() + x) * 4) as usize..][..4].try_into().unwrap() }
fn has(p: &Picture, pixel: [u8; 4]) -> bool { p.rgba().as_chunks().0.contains(&pixel) }
fn opaque([r, g, b]: [u8; 3]) -> [u8; 4] { [r, g, b, 255] }

/// The PNG as a reader sees it.
fn decode(png: &[u8]) -> Picture {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).unwrap().into_rgba8();
    Picture::new(image.width(), image.height(), image.into_raw()).unwrap()
}

#[test]
fn no_marks_change_no_pixel() { assert_eq!(marked(&[]), original()) }

#[test]
fn hide_leaves_only_the_block_in_the_saved_png() {
    let hidden = area(18, 9, 41, 21);
    let picture = decode(&marked(&[Mark::Hide(hidden)]).png().unwrap());
    assert!(has(&original(), SECRET) && !has(&picture, SECRET));
    for y in 0..60 { for x in 0..100 { assert_eq!(at(&picture, x, y), if inside(hidden, x, y) { opaque(BLOCK) } else { PAPER }, "{x} {y}") } }
}

/// Another mark over the block, or under it, brings nothing back.
#[test]
fn hide_works_with_the_other_marks_in_any_order() {
    let (hide, arrow, square) = (Mark::Hide(THERE), Mark::Arrow([5.0, 5.0], [35.0, 16.0]), Mark::Box(area(15, 8, 45, 25)));
    for marks in [[hide, arrow, square], [arrow, square, hide], [square, hide, arrow]] {
        let picture = marked(&marks);
        for y in THERE.top..THERE.bottom { for x in THERE.left..THERE.right {
            // An edge of the arrow is a mix of its colour and the block, never of the secret, which has much more green than red.
            let [r, g, ..] = at(&picture, x, y);
            assert!(g <= r.saturating_add(4), "{marks:?}: {:?} at {x} {y}", at(&picture, x, y));
        } }
    }
    let last = marked(&[arrow, square, hide]);
    assert_eq!(at(&last, 30, 15), opaque(BLOCK), "what comes last is on top");
}

#[test]
fn crop_removes_what_is_outside() {
    let picture = decode(&marked(&[Mark::Crop(area(40, 15, 90, 55))]).png().unwrap());
    assert_eq!((picture.width(), picture.height()), (50, 40));
    assert!(!has(&picture, SECRET));
    let picture = marked(&[Mark::Crop(area(30, 15, 90, 55))]);
    assert_eq!([at(&picture, 9, 4), at(&picture, 10, 4), at(&picture, 9, 5)], [SECRET, PAPER, PAPER], "the pixels are in their place");
    // A second crop is a part of the first.
    let markup = marked(&[Mark::Crop(area(30, 15, 90, 55)), Mark::Crop(area(0, 0, 50, 30))]);
    assert_eq!((markup.width(), markup.height()), (20, 15));
}

/// The marks stay on the same thing when the crop moves the corner.
#[test]
fn marks_stay_in_place_after_a_crop() {
    let marks = [Mark::Hide(THERE), Mark::Box(area(10, 5, 60, 40)), Mark::Arrow([80.0, 50.0], [45.0, 25.0])];
    let whole = marked(&marks);
    let crop = area(25, 8, 85, 52);
    for order in [[&marks[..], &[Mark::Crop(crop)]].concat(), [&[Mark::Crop(crop)], &marks[..]].concat()] {
        let picture = marked(&order);
        for y in 0..44 { for x in 0..60 { assert_eq!(at(&picture, x, y), at(&whole, x + 25, y + 8), "{x} {y}") } }
    }
}

#[test]
fn a_box_has_lines_inside_its_area_and_leaves_the_middle() {
    let there = area(50, 30, 80, 50);
    let picture = marked(&[Mark::Box(there)]);
    for y in 0..60 { for x in 0..100 {
        let line = inside(there, x, y) && !inside(area(53, 33, 77, 47), x, y);
        let expected = if line { opaque(LINE) } else { at(&original(), x, y) };
        assert_eq!(at(&picture, x, y), expected, "{x} {y}");
    } }
    // One that is thinner than its lines is only lines.
    assert_eq!(at(&marked(&[Mark::Box(area(60, 40, 62, 41))]), 61, 40), opaque(LINE));
}

#[test]
fn an_arrow_has_its_head_at_the_end() {
    let picture = marked(&[Mark::Arrow([50.0, 45.5], [90.0, 45.5])]);
    let tall = |x: u32| (0..60).filter(|y| at(&picture, x, *y) == opaque(LINE)).count();
    assert_eq!((tall(48), tall(60), tall(92)), (0, 3, 0));
    assert!(tall(76) >= 12 && tall(76) > tall(84) && tall(84) > tall(88), "{} {} {}", tall(76), tall(84), tall(88));
    // In each direction, near the edge, and shorter than its head.
    for to in [[50.0, 1.0], [99.9, 59.9], [0.0, 30.0], [52.0, 31.0]] { assert!(has(&marked(&[Mark::Arrow([50.0, 30.0], to)]), opaque(LINE)), "{to:?}") }
}

#[test]
fn an_arrow_over_clear_pixels_keeps_its_colour() {
    let mut markup = Markup::new(Picture::new(40, 20, vec![0; 3200]).unwrap(), 3.0);
    markup.add(Mark::Arrow([2.0, 10.0], [38.0, 11.0]));
    let picture = markup.picture();
    for pixel in picture.rgba().as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 0) { assert_eq!(pixel[..3], LINE) }
}

#[test]
fn undo_takes_the_last_mark_back() {
    let mut markup = Markup::new(original(), 3.0);
    markup.add(Mark::Crop(area(0, 0, 50, 50)));
    let before = markup.picture();
    markup.add(Mark::Hide(THERE));
    assert_eq!(markup.undo(), Some(Mark::Hide(THERE)));
    assert_eq!(markup.picture(), before);
    assert_eq!(markup.undo(), Some(Mark::Crop(area(0, 0, 50, 50))));
    assert_eq!((markup.picture(), markup.undo(), markup.is_empty()), (original(), None, true));
}

#[test]
fn a_mark_outside_the_picture_is_none() {
    let mut markup = Markup::new(original(), 3.0);
    markup.add(Mark::Crop(area(50, 0, 100, 60)));
    for mark in [Mark::Hide(THERE), Mark::Crop(area(0, 0, 50, 60)), Mark::Box(area(60, 60, 70, 90)), Mark::Hide(area(60, 5, 60, 9)), Mark::Arrow([60.0, 9.0], [60.0, 9.0])] { assert!(!markup.add(mark), "{mark:?}") }
    // One that is partly outside is cut.
    assert!(markup.add(Mark::Hide(area(90, 50, 400, 900))));
    assert_eq!(at(&markup.picture(), 49, 59), opaque(BLOCK));
}

/// A block covers each pixel that the pointer touched, and the corners come in any order.
#[test]
fn an_area_has_each_pixel_that_it_touches() {
    assert_eq!(Area::between([40.2, 9.9], [20.7, 20.1]), area(20, 9, 41, 21));
    assert_eq!(Area::between([-5.0, -1.0], [3.0, 2.0]), area(0, 0, 3, 2));
}

/// Nothing about the user or the computer is in the file.
#[test]
fn the_png_has_only_pixels() {
    let png = marked(&[Mark::Hide(THERE)]).png().unwrap();
    let (mut at, mut kinds) = (8, vec![]);
    while at < png.len() {
        kinds.push(String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned());
        at += 12 + u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
    }
    kinds.dedup();
    assert_eq!(kinds, ["IHDR", "sRGB", "IDAT", "IEND"]);
    assert!(png.len() < 2000, "it is compressed: {} bytes", png.len());
}

#[test]
fn a_picture_needs_as_many_pixels_as_its_size() {
    for (width, height, bytes) in [(0, 5, 0), (2, 2, 15), (2, 2, 17), (u32::MAX, u32::MAX, 4)] { assert!(Picture::new(width, height, vec![0; bytes]).is_none()) }
}
