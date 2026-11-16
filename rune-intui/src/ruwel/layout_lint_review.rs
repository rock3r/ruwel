//! Review cases for #288 (layout linter). Each test states the behaviour the review expects.
use super::layout_lint::*;
use rune::{Color, Cx, El, Env, ScrollSpec, col, el, row, text};

const VIEW: (f32, f32) = (320.0, 200.0);
const LONG: &str = "Open windows close, and anything not saved in this session may be lost for good.";

fn settle(view: fn(&(), &mut Cx<()>) -> El) -> rune::Runtime<()> {
    let mut rt = crate::ruwel::fonts::runtime((), view, VIEW, Env::new(false, 2.0));
    rt.frame(0.0);
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    rt
}

fn lint_of(view: fn(&(), &mut Cx<()>) -> El) -> Vec<Violation> {
    lint(&settle(view).elements(), VIEW)
}

fn on(vs: &[Violation], rule: &str, key: &str) -> Option<f32> {
    vs.iter().find(|v| v.rule == rule && v.element_key.as_deref() == Some(key)).map(|v| v.overflow_pt)
}

// Review point 1: a non-text sibling that leaves a row is that sibling's `escape`, not the label's
// `text-overflow` (the label's own glyphs fit; only a label whose own unshrunk width causes the
// overflow is blamed).
#[test]
fn a_sibling_leaving_a_row_is_not_blamed_on_the_row_s_label() {
    fn wide_bar(_: &(), _: &mut Cx<()>) -> El {
        col().child(row().key("row").w(100.0).child(text("OK").key("ok")).child(el().key("bar").w(200.0).h(10.0).fill(Color::WHITE)))
    }
    fn pushed_dot(_: &(), _: &mut Cx<()>) -> El {
        col().child(row().key("row").w(100.0).child(text("Name").key("name").grow(1.0)).child(el().key("dot").w(8.0).h(8.0).fill(Color::WHITE).ml(100.0)))
    }
    let vs = lint_of(wide_bar);
    assert!(on(&vs, "escape", "bar").is_some(), "the bar leaves the row: {vs:?}");
    assert_eq!(on(&vs, "text-overflow", "ok"), None, "\"OK\" fits; only the bar is at fault: {vs:?}");
    let vs = lint_of(pushed_dot);
    assert!(on(&vs, "escape", "dot").is_some(), "the dot leaves the row: {vs:?}");
    assert_eq!(on(&vs, "text-overflow", "name"), None, "\"Name\" fits; only the dot is at fault: {vs:?}");
}

// Review point 2: a cut made by a clip that does not scroll stays a cut after the list around it
// scrolls, and review point 3: a cut already reported as `clip` is not duplicated as `text-overflow`.
#[test]
fn a_badge_cut_by_a_fixed_clip_stays_flagged_after_its_list_scrolls() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let mut rows = col().child(col().key("pill").w(140.0).h(8.0).clip_rounded(4.0).child(text("Sliced badge").key("badge").h(18.0)));
        for i in 0..10 {
            rows = rows.child(text(format!("Row {i}")).h(24.0));
        }
        col().child(col().key("vlist").w(160.0).h(80.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
    }
    let mut rt = settle(view);
    let at_rest = lint(&rt.elements(), VIEW);
    assert!(on(&at_rest, "clip", "badge").is_some(), "at rest the pill cuts the badge: {at_rest:?}");
    assert_eq!(on(&at_rest, "text-overflow", "badge"), None, "one rule per cut: {at_rest:?}");
    rt.pointer_move(40.0, 30.0);
    rt.wheel_xy(40.0, 30.0, 0.0, -2.0);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    let els = rt.elements();
    let badge = els.iter().find(|e| e.key.as_deref() == Some("badge")).unwrap();
    assert!(badge.scrolled[1] > 1.0 && badge.visible[3] < badge.rect[3] - 10.0, "scrolled and still cut: {badge:?}");
    let vs = lint(&els, VIEW);
    assert!(on(&vs, "clip", "badge").is_some(), "the pill still cuts the badge after 2 pt of scroll: {vs:?}");
    assert_eq!(on(&vs, "text-overflow", "badge"), None, "one rule per cut after scroll: {vs:?}");
}

// Cases the linter already gets right.

#[test]
fn a_two_line_clamp_passes() {
    fn free(_: &(), _: &mut Cx<()>) -> El {
        col().child(col().w(120.0).child(text(LONG).key("clamp").max_lines(2)))
    }
    fn fixed(_: &(), _: &mut Cx<()>) -> El {
        col().child(col().w(120.0).h(32.0).items_start().child(text(LONG).key("clamp").max_lines(2)))
    }
    assert_eq!(lint_of(free), Vec::new());
    assert_eq!(lint_of(fixed), Vec::new());
}

#[test]
fn a_clip_fade_counts_as_a_clip() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().child(col().key("fade").w(160.0).h(10.0).clip_fade(0.0, 0.0, 0.0, 4.0).child(text("Faded status").key("faded").h(20.0)))
    }
    let vs = lint_of(view);
    assert!(on(&vs, "clip", "faded").is_some(), "{vs:?}");
    assert_eq!(on(&vs, "text-overflow", "faded"), None, "one rule per cut: {vs:?}");
}

#[test]
fn a_scaled_parent_reports_only_the_real_spill() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().child(col().w(100.0).scale(0.5).child(text("Scaled label that is wide").key("sl")))
    }
    let vs = lint_of(view);
    let pt = on(&vs, "text-overflow", "sl").expect("the 148 pt label spills out of its 100 pt box");
    assert!((pt - 24.2).abs() < 0.5, "half of the 48 pt spill at scale 0.5, got {pt}");
}

#[test]
fn an_unbreakable_word_in_wrapped_text_is_flagged() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().child(col().w(60.0).child(text("Supercalifragilisticexpialidocious").key("word").wrap()))
    }
    assert!(on(&lint_of(view), "text-overflow", "word").is_some_and(|pt| pt > 100.0));
}

// Review point 4: a label past the window edge with no tighter inner container reports `offscreen`
// once rather than duplicating the same excess as `text-overflow`.
#[test]
fn a_label_past_the_window_edge_reports_offscreen() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        row().w(400.0).child(el().w(280.0).h(10.0)).child(text("Edge label").key("edge"))
    }
    let vs = lint_of(view);
    assert!(on(&vs, "offscreen", "edge").is_some(), "{vs:?}");
    assert_eq!(on(&vs, "text-overflow", "edge"), None, "one rule when only the window bounds it: {vs:?}");
}
