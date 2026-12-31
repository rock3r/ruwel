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

// #295: false positives found in the second #288 review round.

fn scroll_down(rt: &mut rune::Runtime<()>, dy: f32) {
    rt.pointer_move(40.0, 30.0);
    rt.wheel_xy(40.0, 30.0, 0.0, -dy);
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

/// A raised row that scrolls half out of its list is cut by the scroll viewport, not by a fixed
/// clip: `clip`'s walk goes on past the raised row to the viewport.
#[test]
fn a_raised_row_scrolled_under_its_list_s_edge_is_not_a_clip() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let mut rows = col();
        for i in 0..8 {
            let t = text(format!("Row {i}")).h(20.0);
            rows = rows.child(if i == 1 { t.key("raised_row").raise() } else { t });
        }
        col().child(col().key("vlist").w(160.0).h(80.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
    }
    let mut rt = settle(view);
    scroll_down(&mut rt, 30.0);
    let els = rt.elements();
    let r = els.iter().find(|e| e.key.as_deref() == Some("raised_row")).unwrap();
    assert!(r.raised && r.visible[3] < r.rect[3] - 5.0, "the row is raised and half scrolled out: {r:?}");
    let vs = lint(&els, VIEW);
    assert_eq!(on(&vs, "clip", "raised_row"), None, "the scroll viewport cuts the row: {vs:?}");
}

/// In a row packed from the start, a label's width pushes only the mates after it. A mate before
/// it that leaves the row's left edge by its own negative margin is that mate's `escape` alone.
#[test]
fn a_mate_leaving_a_row_s_start_is_not_blamed_on_the_label_after_it() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().pl(40.0).child(
            row().key("row").w(100.0)
                .child(el().key("lead").w(30.0).h(10.0).fill(Color::WHITE).ml(-20.0))
                .child(text("Label").key("lbl")),
        )
    }
    let vs = lint(&settle(view).elements(), VIEW);
    assert!(on(&vs, "escape", "lead").is_some(), "the lead leaves the row: {vs:?}");
    assert_eq!(on(&vs, "text-overflow", "lbl"), None, "\"Label\" pushes nothing to its left: {vs:?}");
}

/// The other side of the rule above: in a row packed to its end, a label too wide to shrink pushes
/// the mate before it past the row's start, and the label is still the one blamed.
#[test]
fn an_end_packed_label_that_pushes_its_mate_past_the_start_is_blamed() {
    const LABEL: &str = "Open files stay visible in the sidebar.";
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().pl(40.0).child(
            row().key("row").w(223.0).justify_end()
                .child(el().key("chip").w(40.0).h(16.0).fill(Color::WHITE))
                .child(text(LABEL).key("lbl").font(crate::ruwel::Theme::light().body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)),
        )
    }
    let vs = lint_of(view);
    assert!(on(&vs, "text-overflow", "lbl").is_some_and(|pt| pt > 30.0), "the label pushes the chip out: {vs:?}");
}

/// A sticky header draws over the rows scrolling under it by design (it has a fill). That is not
/// two texts colliding.
#[test]
fn a_stuck_header_over_the_rows_under_it_is_not_text_overlap() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        let mut sec = col().child(text("Section").key("hdr").h(20.0).fill(Color::WHITE).sticky_top(0.0));
        for i in 0..8 {
            sec = sec.child(text(format!("Item {i}")).h(20.0));
        }
        col().child(col().key("vlist").w(160.0).h(80.0).scroll(ScrollSpec { stick_bottom: false }).child(sec))
    }
    let mut rt = settle(view);
    scroll_down(&mut rt, 30.0);
    let els = rt.elements();
    let hdr = els.iter().find(|e| e.key.as_deref() == Some("hdr")).unwrap();
    assert!(hdr.stuck > 1.0, "the header is stuck: {hdr:?}");
    let vs = lint(&els, VIEW);
    assert!(!vs.iter().any(|v| v.rule == "text-overlap"), "{vs:?}");
}
