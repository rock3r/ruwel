//! Centring lands on whole device pixels, as in Compose (#139): `rune-pixel-centring.patch` rounds
//! a centred child's offset in its parent, half up, as Compose's `Alignment.Center` and
//! `Arrangement.Center` round theirs. Nothing else is rounded.
use rune::render::KIND_GLYPH;
use rune::{Color, Cx, El, Env, Runtime, ScrollSpec, col, el, row, text};

#[derive(Default)]
struct S;

/// A 48 pt row with 12 pt of padding that centres a 15.5 pt child across, a 100 pt column that
/// centres the same child along, and a start-aligned column where a 0.25 pt spacer puts the child
/// at a fraction.
fn view(_: &S, _: &mut Cx<S>) -> El {
    col()
        .child(row().h(48.0).padding(12.0).center_y().child(el().key("across").size(40.0, 15.5)))
        .child(col().h(100.0).center().child(el().key("along").size(40.0, 15.5)))
        .child(col().child(el().h(0.25)).child(el().key("start").size(40.0, 15.5)))
}

fn y(rt: &Runtime<S>, key: &str) -> f32 {
    let els = rt.elements();
    let e = els.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
    let parent = els.iter().find(|p| Some(&p.path) == e.path.rsplit_once('/').map(|(p, _)| p.to_string()).as_ref()).unwrap();
    e.rect[1] - parent.rect[1]
}

#[test]
fn a_centred_offset_rounds_to_device_pixels_at_every_scale() {
    // The row centres the child at 12 + (24 - 15.5) / 2 = 16.25 pt, and the column at
    // (100 - 15.5) / 2 = 42.25 pt; each rounds half up in device pixels.
    for (scale, across, along) in [(1.0, 16.0, 42.0), (1.5, 24.0 / 1.5, 63.0 / 1.5), (2.0, 16.5, 42.5), (3.0, 49.0 / 3.0, 127.0 / 3.0)] {
        let mut rt = crate::ruwel::fonts::runtime(S, view, (200.0, 200.0), Env::new(false, scale));
        rt.frame(0.0);
        assert!((y(&rt, "across") - across).abs() < 1e-4, "{scale}x across: {}", y(&rt, "across"));
        assert!((y(&rt, "along") - along).abs() < 1e-4, "{scale}x along: {}", y(&rt, "along"));
        assert!((y(&rt, "start") - 0.25).abs() < 1e-4, "{scale}x: a start-aligned child keeps its offset");
    }
}

/// How high the content above the rows is, and whether the rows have a fill.
struct Above(f32, bool);

/// Rows of centred text at the bottom of a scroll that sticks to its end, under content that
/// changes height.
fn rows_under(s: &Above, _: &mut Cx<Above>) -> El {
    let rows = (0..8).map(|i| {
        let row = row().key(format!("r{i}")).w_full().h(28.0).center_y().child(text("Stable row"));
        if s.1 { row.fill(Color::WHITE) } else { row }
    });
    let content = rows.fold(col().w_full().child(el().w_full().h(s.0)), |c, r| c.child(r));
    col().w_full().h_full().child(col().key("scroll").w_full().grow(1.0).shrink().scroll(ScrollSpec { stick_bottom: true }).child(content))
}

/// Centred text stays on the same device pixels when content above it changes height and the scroll
/// keeps the rows where they are (#779). Where a row is a whole number of pixels tall, that is in
/// the window. Elsewhere (1.8x, 50.4 px) Rune rounds the content's offset and each row's place in it
/// apart, so a row itself can move by a pixel, and the text must keep its place in the row.
#[test]
fn centred_text_in_a_scroll_stays_put_when_content_above_it_changes_height() {
    for (scale, filled) in [1.25, 1.5, 1.8, 2.0].into_iter().flat_map(|s| [(s, false), (s, true)]) {
        let whole = (28.0_f32 * scale).fract() == 0.0;
        if !whole && !filled { continue } // No row box to compare with.
        let mut rt = crate::ruwel::fonts::runtime(Above(200.0, filled), rows_under, (200.0, 150.0), Env::new(true, scale));
        rt.frame(0.0);
        let drawn = |rt: &Runtime<Above>| {
            let mut row = 0.0;
            super::layout_lint::window_instances(rt).iter().map(|i| {
                let glyph = i.params[1] == KIND_GLYPH;
                if !glyph && !whole { row = i.rect[1]; }
                (glyph, i.rect[1] - row)
            }).collect::<Vec<_>>()
        };
        let before = drawn(&rt);
        assert!(before.iter().any(|&(glyph, _)| glyph));
        for above in [200.3, 210.7, 180.4, 200.0] {
            rt.update(move |s, tx| { tx.instant(); s.0 = above });
            rt.frame(1.0 / 60.0);
            assert_eq!(drawn(&rt), before, "{scale}x, filled {filled}, with {above} pt above");
        }
    }
}

/// A label in a padded box in each row of a scroll, as in Jewel's list items.
fn padded_rows(_: &S, _: &mut Cx<S>) -> El {
    let rows = (0..4).map(|i| {
        let label = el().key(format!("label{i}")).w(20.0).h(16.0);
        row().w_full().h(24.0).py(1.0).child(row().w_full().h_full().center_y().child(label))
    });
    col().w_full().h_full().child(col().w_full().grow(1.0).shrink().scroll(ScrollSpec::default()).child(rows.fold(col().w_full(), |c, r| c.child(r))))
}

/// Inside a row, the boxes around a centred child count: at 1.5x the box of a list item starts 1.5 px
/// down its row, and its label still lands 6 px down the row, as Jewel draws it (#779).
#[test]
fn a_label_in_a_padded_box_of_a_scrolled_row_lands_on_whole_pixels() {
    let mut rt = Runtime::new(S, padded_rows, (200.0, 150.0), Env::new(true, 1.5));
    rt.frame(0.0);
    for i in 0..4 {
        let top = rt.elements().iter().find(|e| e.key.as_deref() == Some(&format!("label{i}"))).unwrap().rect[1] * 1.5;
        assert!((top - (36.0 * i as f32 + 6.0)).abs() < 0.05, "label {i} is {top} px down");
    }
}

/// A row whose top padding grows as much as the content above it shrinks, so the memoised box in it
/// stays where it is in the window while the row moves.
fn row_around_a_memo(s: &Above, _: &mut Cx<Above>) -> El {
    fn boxed(_: &()) -> El { row().w_full().h(22.0).center_y().child(el().key("label").w(20.0).h(16.0)) }
    let holder = row().w_full().h(22.0).child(crate::ruwel::memo::memo_pure("box", (), boxed));
    let content = col().w_full().child(el().w_full().h(41.0 - s.0))
        .child(row().key("row").w_full().h(26.0).pt(s.0).child(holder))
        .child(el().w_full().h(200.0));
    col().w_full().h_full().child(col().w_full().grow(1.0).shrink().scroll(ScrollSpec::default()).child(content))
}

/// A label that a commit reuses is centred again when its row moves around it: its place in the row
/// decides how it rounds (#779).
#[test]
fn a_reused_label_in_a_scrolled_row_is_centred_again_when_its_row_moves() {
    let mut rt = Runtime::new(Above(1.0, false), row_around_a_memo, (200.0, 150.0), Env::new(true, 1.5));
    rt.frame(0.0);
    for (top, down) in [(1.4, 7.0), (1.2, 6.0), (1.0, 6.0)] {
        rt.update(move |s, tx| { tx.instant(); s.0 = top });
        rt.frame(1.0 / 60.0);
        let y = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect[1] * 1.5;
        let y = y("label") - y("row");
        assert!((y - down).abs() < 0.05, "the label is {y} px down its row with {top} pt of padding");
    }
}
