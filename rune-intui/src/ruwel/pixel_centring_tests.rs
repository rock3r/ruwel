//! Centring lands on whole device pixels, as in Compose (#139): `rune-pixel-centring.patch` rounds
//! a centred child's offset in its parent, half up, as Compose's `Alignment.Center` and
//! `Arrangement.Center` round theirs. Nothing else is rounded.
use rune::{Cx, El, Env, Runtime, col, el, row};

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
