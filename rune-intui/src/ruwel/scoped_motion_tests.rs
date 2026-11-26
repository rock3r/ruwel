//! A press snaps the control's own state, not the app's animation (#443), and what `Ix` keeps for a
//! control that is removed or disabled during a gesture.
//!
//! Ruwel's handlers call `tx.instant()`, which lands every change of their commit. An app marks the
//! part of its window whose changes should keep their motion with `El::keeps_motion`
//! (`rune-keeps-motion.patch`): a section a checkbox reveals grows in while the checkbox draws its
//! new state in one frame.
use super::*;
use crate::ruwel::{ButtonKind, Icons, Ix, Theme, button, checkbox::checkbox};
use rune::{Cx, El, ElementInfo, Env, Runtime, col, el};
use std::sync::Arc;

struct App { ix: Ix, icons: Icons, open: bool, keeps: bool, shown: bool, enabled: bool, clicks: u32 }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn app(keeps: bool) -> App {
    App { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), open: false, keeps, shown: true, enabled: true, clicks: 0 }
}

const SCALE: f32 = 2.0;

/// A checkbox that shows a section, and a button that does the same, over a column that holds the
/// section and a footer the section pushes down. A second button, `go`, that the tests remove or
/// disable.
fn view(s: &App, _: &mut Cx<App>) -> El {
    let t = &Theme::light();
    let mut body = col().key("body").w_full()
        .children(s.open.then(|| el().key("section").h(80.0).w_full().fill(t.palette.gray(10))))
        .child(el().key("footer").h(20.0).w(100.0).fill(t.palette.gray(8)));
    if s.keeps { body = body.keeps_motion(); }
    let mut root = col().w_full().h_full().padding(16.0).gap(8.0).fill(t.palette.gray(14))
        .child(checkbox(s, t, &s.icons, SCALE, "reveal", "Show details", s.open, true, |s: &mut App| s.open = !s.open))
        .child(button(s, t, "toggle", "Toggle", ButtonKind::Outlined, true, |s: &mut App| s.open = !s.open));
    if s.shown {
        root = root.child(button(s, t, "go", "Go", ButtonKind::Default, s.enabled, |s: &mut App| s.clicks += 1));
    }
    root.child(body)
}

fn runtime(keeps: bool) -> Runtime<App> {
    let mut rt = fonts::runtime(app(keeps), view, (320.0, 320.0), Env::new(false, SCALE));
    settle(&mut rt);
    rt
}
fn settle(rt: &mut Runtime<App>) { for _ in 0..90 { rt.frame(1.0 / 60.0); } }
fn find(rt: &Runtime<App>, k: &str) -> Option<ElementInfo> { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)) }
/// Whether the element at `path` is the one at `root` or inside it.
fn within(path: &str, root: &str) -> bool { path.strip_prefix(root).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')) }

/// What is drawn of every element outside `body`, as numbers that compare exactly.
fn outside_body(rt: &Runtime<App>) -> Vec<(String, Vec<u32>)> {
    let body = find(rt, "body").unwrap().path;
    rt.elements().into_iter().filter(|e| !within(&e.path, &body)).map(|e| {
        let nums = e.rect.iter().chain(&e.target).chain(&[e.opacity, e.fill.r, e.fill.g, e.fill.b, e.fill.a])
            .chain(e.text_color.as_ref().map(|c| [c.r, c.g, c.b, c.a]).iter().flatten()).map(|v| v.to_bits()).collect();
        (e.path, nums)
    }).collect()
}

/// A press and release on `k`, with one short frame after.
fn click(rt: &mut Runtime<App>, k: &str) {
    let (x, y) = rt.find(k).unwrap();
    rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

/// (1) A press that starts an app animation: the checkbox and the button that toggle the section
/// draw their new state in the first frame, while the section in a `keeps_motion` column grows in
/// over the frames after.
#[test]
fn a_press_snaps_the_control_and_the_section_it_opens_animates() {
    for control in ["reveal", "toggle"] {
        let mut rt = runtime(true);
        click(&mut rt, control);
        assert!(rt.state.open, "{control} opened the section");
        let first = outside_body(&rt);
        let footer = find(&rt, "footer").unwrap();
        assert!(footer.rect[1] < footer.target[1] - 1.0, "{control}: the footer moves down on its spring, {footer:?}");
        assert!(find(&rt, "section").unwrap().opacity < 1.0, "{control}: the section fades in");
        // It moves over several frames, not in one jump.
        let mut ys = vec![footer.rect[1]];
        for _ in 0..30 { rt.frame(1.0 / 60.0); ys.push(find(&rt, "footer").unwrap().rect[1]); }
        let steps = ys.windows(2).filter(|w| w[1] != w[0]).count();
        assert!(steps >= 5, "{control}: the footer moves on many frames, {ys:?}");
        settle(&mut rt);
        assert_eq!(first, outside_body(&rt), "{control}: the controls drew their end state in the first frame");
        let footer = find(&rt, "footer").unwrap();
        assert_eq!(footer.rect, footer.target);
        // Closing plays the section's exit too.
        click(&mut rt, control);
        assert!(find(&rt, "section").is_some_and(|s| s.exiting), "{control}: the section fades out");
        settle(&mut rt);
        assert!(find(&rt, "section").is_none());
    }
}

/// Without `keeps_motion`, the press's commit stays instant as before: the section and the footer
/// land in the first frame. This is what an Int UI window that animates nothing wants.
#[test]
fn without_keeps_motion_the_press_lands_everything() {
    let mut rt = runtime(false);
    click(&mut rt, "reveal");
    let footer = find(&rt, "footer").unwrap();
    assert_eq!(footer.rect, footer.target);
    assert_eq!(find(&rt, "section").unwrap().opacity, 1.0);
}

/// `El::keeps_motion` on its own (`rune-keeps-motion.patch`): a subtree that keeps its motion in a
/// `Tx::instant` commit, while what is outside it lands, colours included.
mod keeps_motion {
    use rune::{Color, Cx, El, ElementInfo, Env, Runtime, col, el, row};

    const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    const BLUE: Color = Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 };

    #[derive(Default)]
    struct App { open: bool, keeps: bool }

    /// A control whose width and fill follow `open`, and a column that shows a section while
    /// `open`, over a footer the section pushes down. The section's fill changes too.
    fn view(s: &App, _: &mut Cx<App>) -> El {
        let control = el().key("control").size(if s.open { 60.0 } else { 30.0 }, 20.0).fill(if s.open { RED } else { BLUE });
        let mut body = col().key("body").w(200.0)
            .children(s.open.then(|| el().key("section").size(100.0, 40.0)))
            .child(el().key("footer").size(100.0, 20.0).fill(if s.open { RED } else { BLUE }));
        if s.keeps { body = body.keeps_motion(); }
        col().size(200.0, 200.0).child(row().child(control)).child(body)
    }

    fn find(rt: &Runtime<App>, key: &str) -> Option<ElementInfo> { rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)) }

    fn runtime(keeps: bool) -> Runtime<App> {
        let mut rt = Runtime::new(App { open: false, keeps }, view, (200.0, 200.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn a_subtree_that_keeps_motion_animates_in_an_instant_commit_while_the_rest_lands() {
        let mut rt = runtime(true);
        rt.update(|s, tx| { tx.instant(); s.open = true });
        rt.frame(1.0 / 60.0);
        let control = find(&rt, "control").unwrap();
        assert_eq!((control.rect, control.fill), (control.target, RED), "the control lands");
        let footer = find(&rt, "footer").unwrap();
        assert!(footer.rect[1] < footer.target[1] - 1.0, "the footer moves down on its spring: {footer:?}");
        assert_eq!(footer.fill, RED, "its colour lands with the commit");
        assert!(find(&rt, "section").unwrap().opacity < 1.0, "the section fades in");
        for _ in 0..120 { rt.frame(1.0 / 60.0); }
        let footer = find(&rt, "footer").unwrap();
        assert_eq!(footer.rect, footer.target, "and comes to rest");
        rt.update(|s, tx| { tx.instant(); s.open = false });
        rt.frame(1.0 / 60.0);
        assert!(find(&rt, "section").is_some_and(|s| s.exiting), "the section fades out");
    }

    #[test]
    fn without_it_an_instant_commit_lands_everything() {
        let mut rt = runtime(false);
        rt.update(|s, tx| { tx.instant(); s.open = true });
        rt.frame(1.0 / 60.0);
        let footer = find(&rt, "footer").unwrap();
        assert_eq!(footer.rect, footer.target);
        assert_eq!(find(&rt, "section").unwrap().opacity, 1.0);
        rt.update(|s, tx| { tx.instant(); s.open = false });
        rt.frame(1.0 / 60.0);
        assert!(find(&rt, "section").is_none_or(|s| !s.exiting));
    }

    #[test]
    fn a_settle_still_lands_a_subtree_that_keeps_motion() {
        let mut rt = runtime(true);
        rt.update(|s, tx| { tx.settle(); s.open = true });
        rt.frame(1.0 / 60.0);
        let footer = find(&rt, "footer").unwrap();
        assert_eq!(footer.rect, footer.target);
        assert_eq!(find(&rt, "section").unwrap().opacity, 1.0);
    }
}

/// What `Ix` holds for `go`, and whether Rune has focused it.
fn go_state(rt: &Runtime<App>) -> (bool, bool, bool, bool) {
    let st = rt.state.ix.state("go", rt.state.enabled);
    (st.hovered, st.pressed, st.focused, rt.elements().into_iter().any(|e| e.focused && e.key.as_deref() == Some("go")))
}

/// How `go` is drawn: each of its elements' rectangle, fill, text colour and opacity. Elements of
/// no size draw nothing, such as the child that drops the state of a control disabled while held.
fn go_drawn(rt: &Runtime<App>) -> Vec<String> {
    let go = find(rt, "go").unwrap().path;
    rt.elements().into_iter().filter(|e| within(&e.path, &go) && e.rect[2] * e.rect[3] > 0.0).map(|e| format!("{:?} {:?} {:?} {}", e.rect, e.fill, e.text_color, e.opacity)).collect()
}

/// `go` as a window draws it with the pointer away and nothing focused, enabled or not.
fn go_at_rest(enabled: bool) -> Vec<String> {
    let mut rt = fonts::runtime(App { enabled, ..app(false) }, view, (320.0, 320.0), Env::new(false, SCALE));
    settle(&mut rt);
    go_drawn(&rt)
}

/// (2) A control removed while pressed: Rune ends its hover, its focus and its press (cancelled),
/// and the release that follows clicks nothing. `Ix` keeps the focus of the removed key until the
/// control mounts again, and drops it in the commit that mounts it (#555): it comes back unpressed and
/// unfocused, and hovered again a frame later if the pointer is on it.
#[test]
fn a_control_removed_while_pressed_comes_back_unpressed() {
    let mut rt = runtime(false);
    let (x, y) = rt.find("go").unwrap();
    rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.ix.pressed.as_deref(), Some("go"));
    rt.update(|s, tx| { tx.instant(); s.shown = false });
    for frame in 0..3 {
        rt.frame(1.0 / 60.0);
        assert!(find(&rt, "go").is_none(), "frame {frame}: gone at once");
        assert!(rt.elements().iter().all(|e| !e.focused), "frame {frame}: nothing has Rune's focus");
        // Since Rune 4918969f, the drag handler of a control removed while pressed hears its press
        // end, cancelled (`drag_gone`), so `Ix` ends the press at once.
        assert_eq!(rt.state.ix.pressed.as_deref(), None, "frame {frame}: Ix ends the press of the removed key");
    }
    assert_eq!(rt.state.ix.hovered, None, "Rune ended its hover");
    rt.pointer_up(x, y);
    for _ in 0..3 { rt.frame(1.0 / 60.0); }
    assert_eq!(rt.state.clicks, 0, "the release clicks nothing");
    rt.update(|s, tx| { tx.instant(); s.shown = true });
    rt.frame(1.0 / 60.0);
    assert_eq!(go_state(&rt), (false, false, false, false), "the first frame it is back");
    assert_eq!((rt.state.ix.pressed.as_ref(), rt.state.ix.focused.as_ref()), (None, None));
    rt.frame(1.0 / 60.0);
    assert_eq!(go_state(&rt), (true, false, false, false), "hovered again, as the pointer is on it");
}

/// (3) A control disabled while hovered and focused, as Jewel's `hoverable`, `clickable` and
/// `focusable` end their states when `enabled` turns false: `Ix` drops the hover in the commit that
/// disables it, so from the first frame it draws as a disabled control at rest, and Rune takes the
/// focus away in the next. Enabled again with the pointer away, it is at rest.
#[test]
fn a_control_disabled_while_hovered_and_focused_draws_disabled_at_once() {
    let mut rt = runtime(false);
    click(&mut rt, "go");
    settle(&mut rt);
    assert_eq!((rt.state.clicks, go_state(&rt)), (1, (true, false, true, true)));
    rt.update(|s, tx| { tx.instant(); s.enabled = false });
    rt.frame(1.0 / 60.0);
    assert_eq!((go_state(&rt).0, go_state(&rt).1), (false, false), "neither hovered nor pressed");
    assert_eq!((rt.state.ix.hovered.as_ref(), rt.state.ix.pressed.as_ref()), (None, None), "Ix dropped the hover in that commit");
    assert_eq!(go_drawn(&rt), go_at_rest(false), "drawn as a disabled control at rest");
    rt.frame(1.0 / 60.0);
    assert_eq!(go_state(&rt), (false, false, false, false), "Rune took the focus, and Ix heard it");
    assert_eq!(go_drawn(&rt), go_at_rest(false));
    rt.pointer_move(300.0, 300.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.ix.hovered, None, "the hover ends as the pointer leaves");
    rt.update(|s, tx| { tx.instant(); s.enabled = true });
    settle(&mut rt);
    assert_eq!(go_state(&rt), (false, false, false, false));
    assert_eq!(go_drawn(&rt), go_at_rest(true), "enabled again, at rest");
}

/// A control disabled and enabled again while the pointer stays on it is not hovered until the
/// pointer moves: `Ix` dropped the hover as it was disabled, and Rune hears the hover again on the
/// next move. The `disable` fixture does not compare this case with Jewel.
#[test]
fn a_control_enabled_again_under_the_pointer_is_hovered_after_a_move() {
    let mut rt = runtime(false);
    let (x, y) = rt.find("go").unwrap();
    rt.pointer_move(x, y); settle(&mut rt);
    rt.update(|s, tx| { tx.instant(); s.enabled = false });
    rt.frame(1.0 / 60.0);
    assert!(!go_state(&rt).0);
    rt.update(|s, tx| { tx.instant(); s.enabled = true });
    rt.frame(1.0 / 60.0);
    assert!(!go_state(&rt).0, "not hovered yet");
    rt.pointer_move(x + 1.0, y); rt.frame(1.0 / 60.0);
    assert!(go_state(&rt).0, "hovered after a move");
}

/// A control disabled during a press: `Ix` drops the press in the commit that disables it, the
/// release clicks nothing, and enabled again it is not pressed.
#[test]
fn a_control_disabled_while_pressed_drops_the_press_on_release() {
    let mut rt = runtime(false);
    let (x, y) = rt.find("go").unwrap();
    rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(1.0 / 60.0);
    rt.update(|s, tx| { tx.instant(); s.enabled = false });
    rt.frame(1.0 / 60.0);
    assert_eq!(go_drawn(&rt), go_at_rest(false), "drawn disabled, not pressed");
    rt.pointer_up(x, y);
    for _ in 0..3 { rt.frame(1.0 / 60.0); }
    assert_eq!((rt.state.ix.pressed.as_ref(), rt.state.ix.press_left.as_ref(), rt.state.clicks), (None, None, 0));
    rt.pointer_move(300.0, 300.0);
    rt.update(|s, tx| { tx.instant(); s.enabled = true });
    settle(&mut rt);
    assert_eq!(go_drawn(&rt), go_at_rest(true));
}
