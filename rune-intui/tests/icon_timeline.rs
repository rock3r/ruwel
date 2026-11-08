//! Animated icons on Rune's virtual clock (#33): the app's poll hook hands the frame clock to
//! `Icons::poll`, and the window draws again only when the next animation step is due.
use rune::{Cx, El, Env, Runtime, el};
use ruwel::icons::{AnimationFrame, IconLayer, IconLayout, IconUnit, Icons, Shape};
use std::cell::Cell;
use std::sync::Arc;

struct State { icons: Icons, views: Cell<u32> }

fn layers() -> Vec<IconLayer> {
    let rect = |c: [u8; 4]| IconLayer::shape(c, Shape::rectangle(IconUnit::Px(4), IconUnit::Px(4)), IconLayout::new());
    vec![IconLayer::animation(IconLayout::new(), vec![
        AnimationFrame::new(1000, vec![rect([0xFF, 0, 0, 0xFF])]),
        AnimationFrame::fading(200, 300, 0, vec![rect([0, 0, 0xFF, 0xFF])]),
    ])]
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    s.views.set(s.views.get() + 1);
    el().child(s.icons.icon_layered(&layers(), false, None, 1.0))
}

/// Steps the virtual clock in 60 Hz frames until `until` seconds, and returns the clock.
fn run_until(rt: &mut Runtime<State>, clock: &mut f64, until: f64) {
    while *clock + 1.0 / 60.0 <= until + 1e-9 {
        *clock += 1.0 / 60.0;
        rt.frame(1.0 / 60.0);
    }
}

#[test]
fn the_window_draws_again_only_when_the_next_step_is_due() {
    let state = State { icons: Icons::with_sources(Arc::new(|| {}), vec![]), views: Cell::new(0) };
    let mut rt = Runtime::new(state, view, (100.0, 100.0), Env::new(false, 1.0));
    rt.poll = Some(|s, clock, tx| s.icons.poll(clock, tx));
    let mut clock = 0.0;
    rt.frame(0.0);
    let views = |rt: &Runtime<State>| rt.state.views.get();
    assert_eq!(views(&rt), 1);
    // Frame 0 stays for 1000 ms: no draw before it ends.
    run_until(&mut rt, &mut clock, 0.99);
    assert_eq!(views(&rt), 1, "frame 0 needs no draw while it stays");
    // The first frame after 1001 ms draws frame 1's fade in, which then asks for a draw every 50 ms.
    run_until(&mut rt, &mut clock, 1.02);
    assert_eq!(views(&rt), 2);
    run_until(&mut rt, &mut clock, 1.12);
    let during_fade = views(&rt);
    assert!((3..=5).contains(&during_fade), "about one draw per 50 ms during the fade: {during_fade}");
}
